//! Performance test (ignored by default): `cargo test --release --lib mbox::perf_tests -- --ignored --nocapture`.
//!
//! Generates a synthetic mbox of 50,000 varied messages in a temporary directory, then measures
//! the splitter + `parse_message` throughput, sequentially and in parallel (rayon, like the indexer).

use std::io::{BufWriter, Write};
use std::time::Instant;

use rayon::prelude::*;

use super::{MboxSplitter, parse_message};

const MESSAGES: usize = 50_000;
const MIN_MB_PER_S: f64 = 50.0;
const BATCH: usize = 2_000;

fn write_synthetic_mbox(path: &std::path::Path) -> std::io::Result<u64> {
    let mut out = BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?);
    let paragraph = "Hello everyone, here are the minutes of this morning's meeting. \
                     Topics covered: budget, planning, hiring and communication. \
                     From now on we will meet every Monday at 10am in room B.\n";
    let attachment: String = {
        let raw: Vec<u8> = (0..6_000u32).map(|i| (i * 31 % 251) as u8).collect();
        let encoded = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, raw);
        encoded
            .as_bytes()
            .chunks(76)
            .map(|c| String::from_utf8_lossy(c).into_owned() + "\n")
            .collect()
    };
    for i in 0..MESSAGES {
        let day = i % 28 + 1;
        let hour = i % 24;
        write!(
            out,
            "From {i}@xxx Mon Jan {day:02} {hour:02}:00:00 +0000 2024\n\
             X-GM-THRID: {thread}\nX-Gmail-Labels: Inbox,Important,Category Social\n\
             From: =?UTF-8?Q?Ren=C3=A9e_{i}?= <sender{s}@example.com>\nTo: dest{d}@example.org\n\
             Subject: Test message number {i}: café meeting\nDate: Mon, {day:02} Jan 2024 {hour:02}:00:00 +0100\n\
             Message-ID: <msg-{i}@example.com>\nReferences: <msg-{r}@example.com>\nMIME-Version: 1.0\n",
            thread = i / 4,
            s = i % 500,
            d = i % 97,
            r = i.saturating_sub(1),
        )?;
        match i % 4 {
            0 => {
                writeln!(out, "Content-Type: text/plain; charset=utf-8\n")?;
                for _ in 0..12 {
                    out.write_all(paragraph.replace("\nFrom ", "\n>From ").as_bytes())?;
                }
            }
            1 => {
                writeln!(
                    out,
                    "Content-Type: multipart/alternative; boundary=\"alt{i}\"\n"
                )?;
                writeln!(out, "--alt{i}\nContent-Type: text/plain; charset=utf-8\n")?;
                for _ in 0..6 {
                    out.write_all(paragraph.as_bytes())?;
                }
                writeln!(out, "--alt{i}\nContent-Type: text/html; charset=utf-8\n")?;
                for _ in 0..6 {
                    writeln!(out, "<p style=\"color:#333\">{}</p>", paragraph.trim_end())?;
                }
                writeln!(out, "--alt{i}--")?;
            }
            2 => {
                writeln!(out, "Content-Type: text/html; charset=utf-8\n")?;
                writeln!(out, "<html><head><style>p{{margin:0}}</style></head><body>")?;
                for _ in 0..10 {
                    writeln!(out, "<div><p>{}</p></div>", paragraph.trim_end())?;
                }
                writeln!(out, "</body></html>")?;
            }
            _ => {
                writeln!(out, "Content-Type: multipart/mixed; boundary=\"mix{i}\"\n")?;
                writeln!(out, "--mix{i}\nContent-Type: text/plain; charset=utf-8\n")?;
                out.write_all(paragraph.as_bytes())?;
                writeln!(
                    out,
                    "--mix{i}\nContent-Type: application/pdf; name=\"rapport-{i}.pdf\"\n\
                     Content-Disposition: attachment; filename=\"rapport-{i}.pdf\"\n\
                     Content-Transfer-Encoding: base64\n"
                )?;
                out.write_all(attachment.as_bytes())?;
                writeln!(out, "--mix{i}--")?;
            }
        }
        writeln!(out)?;
    }
    out.flush()?;
    Ok(std::fs::metadata(path)?.len())
}

fn mb_per_s(bytes: u64, secs: f64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0) / secs.max(f64::EPSILON)
}

#[test]
#[ignore = "performance test: run with --release -- --ignored --nocapture"]
fn splitter_and_parser_throughput() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("synthetic.mbox");
    let size = write_synthetic_mbox(&path).expect("generation");

    // Sequential: a single thread, splitter + parse_message.
    let start = Instant::now();
    let mut count = 0usize;
    let mut attachments = 0usize;
    for raw in MboxSplitter::open(&path).expect("open") {
        let parsed = parse_message(&raw.expect("message").bytes);
        attachments += parsed.attachments.len();
        count += 1;
    }
    let sequential = mb_per_s(size, start.elapsed().as_secs_f64());
    assert_eq!(count, MESSAGES);
    assert_eq!(attachments, MESSAGES / 4);

    // Parallel: sequential splitter, batched parsing with rayon (indexer pipeline).
    let start = Instant::now();
    let mut splitter = MboxSplitter::open(&path).expect("open");
    let mut parsed_count = 0usize;
    loop {
        let batch: Vec<_> = splitter
            .by_ref()
            .take(BATCH)
            .map(|m| m.expect("message"))
            .collect();
        if batch.is_empty() {
            break;
        }
        parsed_count += batch
            .par_iter()
            .map(|raw| parse_message(&raw.bytes))
            .filter(|p| p.date.is_some())
            .count();
    }
    let parallel = mb_per_s(size, start.elapsed().as_secs_f64());
    assert_eq!(parsed_count, MESSAGES);

    println!(
        "synthetic mbox: {MESSAGES} messages, {:.1} MB; sequential {sequential:.1} MB/s, parallel ({} threads) {parallel:.1} MB/s",
        size as f64 / (1024.0 * 1024.0),
        rayon::current_num_threads(),
    );
    assert!(
        sequential >= MIN_MB_PER_S,
        "sequential throughput {sequential:.1} MB/s < {MIN_MB_PER_S} MB/s"
    );
    assert!(
        parallel >= MIN_MB_PER_S,
        "parallel throughput {parallel:.1} MB/s < {MIN_MB_PER_S} MB/s"
    );
}
