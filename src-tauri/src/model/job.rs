//! Embedding job of one mailbox: reads the stored text of every message of the index, skips the
//! messages whose record is still valid (same recipe fingerprint), embeds the others on a
//! `rayon` pool and appends their records in batches, flushed after each batch. Resumable: an
//! interrupted job continues from the missing messages. Never panics: the encoding of a batch
//! runs under `catch_unwind`, an unreadable document is counted in `failed`.

use std::collections::HashSet;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::SemanticModel;
use super::embedder::{Embedding, fingerprint};
use super::store::{FLAG_EMPTY, Record, StoreWriter, generation_hex, latest};
use crate::error::{AppError, Result};
use crate::index::MailboxIndex;

/// Messages embedded between two flushes (and two cancellation checks).
pub const BATCH: usize = 4096;
/// Superseded or orphan records above this share of the file trigger a compaction.
const COMPACT_RATIO: f64 = 0.25;

/// Result of a job run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobOutcome {
    /// Messages with a valid record.
    pub done: u64,
    /// Messages of the index.
    pub total: u64,
    /// Documents that could not be read or embedded.
    pub failed: u64,
}

impl JobOutcome {
    /// Every message of the index has a valid record.
    pub fn complete(&self) -> bool {
        self.done >= self.total
    }
}

/// What the header of a store records for the current generation of the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coverage {
    /// Messages with a valid record.
    pub done: u64,
    /// Documents that could not be read or embedded.
    pub failed: u64,
    /// The last job walked the whole index.
    pub complete: bool,
}

impl Coverage {
    /// The last job walked the whole index of `total` messages: nothing is left to do until the
    /// generation changes (documents that failed are retried only then).
    pub fn settled(&self, total: u64) -> bool {
        self.complete && self.done + self.failed >= total
    }
}

/// Coverage of a store without reading the index documents, from its header when it was written
/// for the current generation of the index; `None` otherwise (a job must check it).
pub fn recorded_coverage(store: &Path, dim: usize, generation: u64) -> Option<Coverage> {
    let header = super::store::read_header(store)?;
    (header.compatible(dim) && header.index_generation == generation_hex(generation)).then_some(
        Coverage {
            done: header.done,
            failed: header.failed,
            complete: header.complete,
        },
    )
}

/// Embeds the missing messages of `index` into the store at `store`. `progress(done, total)` is
/// called after each batch (callers throttle it). Cancellation between batches returns
/// `AppError::Cancelled` after recording what was written.
///
/// Records of another generation (a reindex moved the store) are trusted by the readers only
/// once this job has checked every one of them against the fingerprint of the current text: the
/// header keeps the previous generation until the walk ends (a cancelled or failed job leaves it
/// unchanged), and the records it could not check are dropped before the new generation is
/// written.
pub fn embed_mailbox(
    index: &MailboxIndex,
    store: &Path,
    model: &SemanticModel,
    pool: &rayon::ThreadPool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<JobOutcome> {
    let generation = index.generation();
    let total = index.stats()?.num_docs;
    let dim = model.dim();
    if let Some(coverage) = recorded_coverage(store, dim, generation)
        && coverage.settled(total)
    {
        progress(coverage.done, total);
        return Ok(JobOutcome {
            done: coverage.done,
            total,
            failed: coverage.failed,
        });
    }
    let existing = latest(store, dim)?;
    let (known, records_in_file) = match existing {
        Some((_, map, count)) => (map, count),
        None => Default::default(),
    };
    let mut writer = StoreWriter::open(store, dim, generation)?;
    let switching = writer.header().index_generation != generation_hex(generation);
    let mut done = 0u64;
    let mut failed = 0u64;
    let mut appended = 0u64;
    let capacity = usize::try_from(total).unwrap_or(0);
    // Ids read from the index, and ids whose latest record is valid for this generation.
    let mut seen: HashSet<u64> = HashSet::with_capacity(capacity);
    let mut validated: HashSet<u64> = HashSet::with_capacity(capacity);
    progress(0, total);
    let mut pending: Vec<(u64, u64, String)> = Vec::with_capacity(BATCH);

    struct Counts<'a> {
        done: &'a mut u64,
        failed: &'a mut u64,
        appended: &'a mut u64,
        validated: &'a mut HashSet<u64>,
    }
    let flush = |pending: &mut Vec<(u64, u64, String)>,
                 writer: &mut StoreWriter,
                 counts: Counts<'_>|
     -> Result<()> {
        if pending.is_empty() {
            return Ok(());
        }
        let batch = std::mem::take(pending);
        let encoded = std::panic::catch_unwind(AssertUnwindSafe(|| {
            pool.install(|| {
                use rayon::prelude::*;
                batch
                    .par_iter()
                    .map(|(_, _, text)| model.encode(text).map(|v| Embedding::quantize(&v)))
                    .collect::<Vec<_>>()
            })
        }));
        let Ok(encoded) = encoded else {
            log::error!("embedding of a batch of {} messages panicked", batch.len());
            *counts.failed += batch.len() as u64;
            return Ok(());
        };
        let records: Vec<Record> = batch
            .iter()
            .zip(encoded)
            .map(|((id, fp, _), embedding)| match embedding {
                Some(e) => Record {
                    id: *id,
                    fingerprint: *fp,
                    scale: e.scale,
                    flags: 0,
                    vector: e.vector,
                },
                None => Record {
                    id: *id,
                    fingerprint: *fp,
                    scale: 0.0,
                    flags: FLAG_EMPTY,
                    vector: vec![0; dim],
                },
            })
            .collect();
        writer.append(&records)?;
        counts.validated.extend(records.iter().map(|r| r.id));
        *counts.done += records.len() as u64;
        *counts.appended += records.len() as u64;
        Ok(())
    };

    let walked = index.for_each_recipe_text(&mut |item| {
        if cancel.load(Ordering::SeqCst) {
            return Err(AppError::Cancelled);
        }
        let Some((id, text)) = item else {
            failed += 1;
            return Ok(());
        };
        seen.insert(id);
        let fp = fingerprint(&text);
        if known.get(&id).is_some_and(|(f, _)| *f == fp) {
            done += 1;
            validated.insert(id);
        } else {
            pending.push((id, fp, text));
        }
        if pending.len() >= BATCH {
            flush(
                &mut pending,
                &mut writer,
                Counts {
                    done: &mut done,
                    failed: &mut failed,
                    appended: &mut appended,
                    validated: &mut validated,
                },
            )?;
            progress(done, total);
        }
        Ok(())
    });
    let walked = walked.and_then(|()| {
        flush(
            &mut pending,
            &mut writer,
            Counts {
                done: &mut done,
                failed: &mut failed,
                appended: &mut appended,
                validated: &mut validated,
            },
        )
    });
    if let Err(e) = walked {
        if let Err(header) = writer.record_progress(done, failed) {
            log::warn!(
                "cannot record the progress of {}: {header}",
                store.display()
            );
        }
        return Err(e);
    }
    progress(done, total);
    let outcome = JobOutcome {
        done,
        total,
        failed,
    };

    // A new generation is written only without unchecked records: the latest record of an id
    // that was not checked (an orphan, an unreadable document, a batch that failed) may describe
    // another message.
    let unchecked = switching && known.keys().any(|id| !validated.contains(id));
    // Compaction also when superseded or orphan records weigh too much.
    let records = records_in_file + appended;
    let heavy =
        records > 0 && (records - done.min(records)) as f64 > records as f64 * COMPACT_RATIO;
    if unchecked || heavy {
        let compacted = if switching {
            writer.compact(|id| validated.contains(&id))
        } else {
            writer.compact(|id| seen.contains(&id))
        };
        writer = match compacted {
            Ok(compacted) => compacted,
            Err(e) => {
                // A reader holding the file (Windows) or a full disk: the records stay as they
                // were, and the next job tries again.
                log::warn!("cannot compact {}: {e}", store.display());
                let mut reopened = StoreWriter::open(store, dim, generation)?;
                if unchecked {
                    reopened.record_progress(done, failed)?;
                    return Ok(outcome);
                }
                reopened
            }
        };
    }
    writer.finish(generation, done, failed, true)?;
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::store::{scan, store_path};
    use crate::model::test_support::fake_model;

    pub(crate) fn pool() -> rayon::ThreadPool {
        rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .expect("pool")
    }

    fn index_with(dir: &Path, bodies: &[(&str, &str)]) -> MailboxIndex {
        crate::index::semantic::tests::index_of(dir, bodies)
    }

    #[test]
    fn every_message_gets_one_record_and_a_second_run_is_free() {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = index_with(
            &dir.path().join("idx"),
            &[
                ("Invoice", "the invoice for march"),
                ("", ""),
                ("Meeting", "réunion de lancement"),
            ],
        );
        let model = fake_model();
        let store = store_path(dir.path());
        let cancel = AtomicBool::new(false);
        let mut calls = Vec::new();
        let outcome = embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |d, t| {
            calls.push((d, t))
        })
        .expect("job");
        assert_eq!(
            outcome,
            JobOutcome {
                done: 3,
                total: 3,
                failed: 0
            }
        );
        assert_eq!(calls.last(), Some(&(3, 3)));
        let mut ids = Vec::new();
        let mut empty = 0;
        scan(&store, 8, |r| {
            ids.push(r.id);
            empty += usize::from(r.is_empty_text());
        })
        .expect("scan");
        ids.sort_unstable();
        assert_eq!(ids, vec![0, 1, 2]);
        // The recipe of the second message is a bare line break: no token.
        assert_eq!(empty, 1);
        assert_eq!(
            recorded_coverage(&store, 8, index.generation()),
            Some(Coverage {
                done: 3,
                failed: 0,
                complete: true
            })
        );
        let size = std::fs::metadata(&store).expect("meta").len();
        let again =
            embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |_, _| {}).expect("again");
        assert_eq!(again.done, 3);
        assert_eq!(std::fs::metadata(&store).expect("meta").len(), size);
    }

    #[test]
    fn a_cancelled_job_resumes_where_it_stopped() {
        let dir = tempfile::tempdir().expect("tempdir");
        let index = index_with(&dir.path().join("idx"), &[("Invoice", "facture")]);
        let model = fake_model();
        let store = store_path(dir.path());
        let cancel = AtomicBool::new(true);
        let err = embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |_, _| {})
            .expect_err("cancelled");
        assert!(matches!(err, AppError::Cancelled));
        assert_eq!(
            recorded_coverage(&store, 8, index.generation()),
            Some(Coverage {
                done: 0,
                failed: 0,
                complete: false
            })
        );
        cancel.store(false, Ordering::SeqCst);
        let outcome = embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |_, _| {})
            .expect("resumed");
        assert!(outcome.complete());
    }

    #[test]
    fn a_new_generation_is_written_only_after_a_complete_walk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let model = fake_model();
        let store = store_path(dir.path());
        let first = index_with(
            &dir.path().join("a"),
            &[
                ("Invoice", "facture"),
                ("Flight", "vol annulé"),
                ("Meeting", "réunion"),
            ],
        );
        embed_mailbox(
            &first,
            &store,
            &model,
            &pool(),
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .expect("first");
        // The first message was deleted: every later id now names another message.
        let second = index_with(
            &dir.path().join("b"),
            &[("Flight", "vol annulé"), ("Meeting", "réunion")],
        );
        let err = embed_mailbox(
            &second,
            &store,
            &model,
            &pool(),
            &AtomicBool::new(true),
            &mut |_, _| {},
        )
        .expect_err("cancelled");
        assert!(matches!(err, AppError::Cancelled));
        // The interrupted job did not vouch for the records under the new generation.
        let header = crate::model::store::read_header(&store).expect("header");
        assert_eq!(header.index_generation, generation_hex(first.generation()));
        assert_eq!(recorded_coverage(&store, 8, second.generation()), None);

        let outcome = embed_mailbox(
            &second,
            &store,
            &model,
            &pool(),
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
        .expect("second");
        assert_eq!((outcome.done, outcome.failed), (2, 0));
        // The orphan record of id 2 was dropped before the new generation was written.
        let mut ids = Vec::new();
        scan(&store, 8, |r| ids.push(r.id)).expect("scan");
        ids.sort_unstable();
        assert_eq!(ids, vec![0, 1]);
        assert_eq!(
            recorded_coverage(&store, 8, second.generation()),
            Some(Coverage {
                done: 2,
                failed: 0,
                complete: true
            })
        );
    }

    #[test]
    fn documents_that_failed_do_not_queue_the_mailbox_again() {
        let dir = tempfile::tempdir().expect("tempdir");
        let model = fake_model();
        let store = store_path(dir.path());
        let index = index_with(
            &dir.path().join("idx"),
            &[("Invoice", "facture"), ("Flight", "vol annulé")],
        );
        let cancel = AtomicBool::new(false);
        embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |_, _| {}).expect("job");
        // As if one document had been unreadable during that walk.
        let mut writer = StoreWriter::open(&store, 8, index.generation()).expect("open");
        writer
            .finish(index.generation(), 1, 1, true)
            .expect("finish");
        drop(writer);
        let coverage = recorded_coverage(&store, 8, index.generation()).expect("coverage");
        assert!(coverage.settled(2));
        assert!(
            !Coverage {
                complete: false,
                ..coverage
            }
            .settled(2)
        );
        let size = std::fs::metadata(&store).expect("meta").len();
        let outcome =
            embed_mailbox(&index, &store, &model, &pool(), &cancel, &mut |_, _| {}).expect("again");
        assert_eq!((outcome.done, outcome.failed, outcome.total), (1, 1, 2));
        assert!(!outcome.complete());
        assert_eq!(std::fs::metadata(&store).expect("meta").len(), size);
    }

    #[test]
    fn records_of_another_generation_are_kept_when_their_text_did_not_change() {
        let dir = tempfile::tempdir().expect("tempdir");
        let model = fake_model();
        let store = store_path(dir.path());
        let cancel = AtomicBool::new(false);
        let first = index_with(
            &dir.path().join("a"),
            &[("Invoice", "facture"), ("Flight", "vol annulé")],
        );
        embed_mailbox(&first, &store, &model, &pool(), &cancel, &mut |_, _| {}).expect("first");
        // A rebuilt index (new generation): one text changed, one message added.
        let second = index_with(
            &dir.path().join("b"),
            &[
                ("Invoice", "facture"),
                ("Flight", "train"),
                ("Rust", "release"),
            ],
        );
        assert_ne!(first.generation(), second.generation());
        let outcome = embed_mailbox(&second, &store, &model, &pool(), &cancel, &mut |_, _| {})
            .expect("second");
        assert_eq!(outcome.done, 3);
        let mut count = 0;
        scan(&store, 8, |_| count += 1).expect("scan");
        // 2 records of the first run + 2 new ones (the unchanged message is not embedded again).
        assert_eq!(count, 4);
        // A third index without the last two messages: orphans and superseded records are
        // compacted away.
        let third = index_with(&dir.path().join("c"), &[("Invoice", "facture")]);
        embed_mailbox(&third, &store, &model, &pool(), &cancel, &mut |_, _| {}).expect("third");
        let mut ids = Vec::new();
        scan(&store, 8, |r| ids.push(r.id)).expect("scan");
        assert_eq!(ids, vec![0]);
    }
}
