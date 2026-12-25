//! The loaded model: tokenizer + int8 table, and the text recipe of a message.
//!
//! `encode(text)`: the text is cut at `max_chars` characters, tokenised, `[UNK]` ids are dropped,
//! the first `max_tokens` ids are kept, their rows (times their scales) are averaged and the result
//! is L2-normalised (model2vec). A text without any token has no vector.

use std::path::Path;

use super::safetensors::Table;
use super::tokenizer::Tokenizer;
use super::{ModelSpec, unreadable};
use crate::error::Result;

/// Characters of the body kept by the recipe.
pub const RECIPE_BODY_CHARS: usize = 2_000;
/// Text encoded once when a model is loaded (accents, a ligature, digits and punctuation: every
/// normaliser has something to do).
const PROBE: &str = "Facture n\u{b0} 12 : r\u{e9}union \u{fb01}nale, l\u{2019}\u{e9}t\u{e9} OK?";

/// A vector quantised for storage: `vector[i] as f32 * scale` approximates the unit vector.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedding {
    pub scale: f32,
    pub vector: Vec<i8>,
}

impl Embedding {
    /// Quantises a vector (`s = max|v| / 127`, `q = round(v / s)`).
    pub fn quantize(values: &[f32]) -> Embedding {
        let mut bytes = vec![0u8; values.len()];
        let scale = super::safetensors::quantize_row(values, &mut bytes);
        Embedding {
            scale,
            vector: bytes.into_iter().map(|b| b as i8).collect(),
        }
    }
}

/// Dot product of an f32 query with a stored int8 vector of scale `scale`.
pub fn dot_i8(query: &[f32], vector: &[i8], scale: f32) -> f32 {
    let mut sum = 0f32;
    for (q, v) in query.iter().zip(vector) {
        sum += q * f32::from(*v);
    }
    sum * scale
}

/// Tokenizer and table of the model, ready to embed.
#[derive(Debug)]
pub struct SemanticModel {
    tokenizer: Tokenizer,
    table: Table,
    spec: ModelSpec,
}

impl SemanticModel {
    /// Loads `model.safetensors` and `tokenizer.json` (no checksum here: the installer checks
    /// the files it downloads, and the installed model is loaded through
    /// [`super::manifest::load_installed`]).
    pub fn load_files(table: &Path, tokenizer: &Path, spec: ModelSpec) -> Result<SemanticModel> {
        let table = std::fs::read(table).map_err(|_| unreadable())?;
        let tokenizer = std::fs::read(tokenizer).map_err(|_| unreadable())?;
        Self::from_bytes(table, &tokenizer, spec)
    }

    /// Model from the bytes of the table and of `tokenizer.json`. The tokenizer encodes a probe
    /// text once (under `catch_unwind`): a table that would make it panic is `model_unreadable`
    /// here rather than a failure of every later embedding.
    pub fn from_bytes(table: Vec<u8>, tokenizer: &[u8], spec: ModelSpec) -> Result<SemanticModel> {
        let table = Table::parse(table, spec)?;
        let tokenizer = Tokenizer::from_json(tokenizer)?;
        if (tokenizer.unk_id() as usize) >= spec.rows {
            return Err(unreadable());
        }
        let probe =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tokenizer.encode(PROBE)));
        if probe.is_err() {
            log::error!("the tokenizer of the AI search model panicked on its probe text");
            return Err(unreadable());
        }
        Ok(SemanticModel {
            tokenizer,
            table,
            spec,
        })
    }

    pub fn spec(&self) -> ModelSpec {
        self.spec
    }

    pub fn dim(&self) -> usize {
        self.spec.dim
    }

    /// Unit vector of `text`, `None` when the text gives no known token.
    pub fn encode(&self, text: &str) -> Option<Vec<f32>> {
        let cut = match text.char_indices().nth(self.spec.max_chars) {
            Some((i, _)) => &text[..i],
            None => text,
        };
        let unk = self.tokenizer.unk_id();
        let ids: Vec<u32> = self
            .tokenizer
            .encode(cut)
            .into_iter()
            .filter(|id| *id != unk)
            .take(self.spec.max_tokens)
            .collect();
        if ids.is_empty() {
            return None;
        }
        let mut acc = vec![0f32; self.spec.dim];
        for id in &ids {
            self.table.add_row(*id as usize, &mut acc);
        }
        let count = ids.len() as f32;
        for v in &mut acc {
            *v /= count;
        }
        let norm = acc.iter().map(|v| v * v).sum::<f32>().sqrt();
        if !norm.is_finite() || norm <= f32::EPSILON {
            return None;
        }
        for v in &mut acc {
            *v /= norm;
        }
        Some(acc)
    }
}

/// Text embedded for a message (recipe version [`super::RECIPE_VERSION`]): the subject, a line
/// break, then the stored body without its quoted lines (first non-space character `>`) and
/// without what follows a signature line (`-- `), cut at [`RECIPE_BODY_CHARS`] characters.
pub fn recipe_text(subject: &str, body: &str) -> String {
    let mut kept = String::with_capacity(body.len().min(RECIPE_BODY_CHARS * 4));
    let mut chars = 0usize;
    for line in body.lines() {
        if line.trim_end() == "--" {
            break;
        }
        if line.trim_start().starts_with('>') {
            continue;
        }
        if chars >= RECIPE_BODY_CHARS {
            break;
        }
        if !kept.is_empty() {
            kept.push('\n');
            chars += 1;
        }
        for c in line.chars() {
            if chars >= RECIPE_BODY_CHARS {
                break;
            }
            kept.push(c);
            chars += 1;
        }
    }
    let mut out = String::with_capacity(subject.len() + 1 + kept.len());
    out.push_str(subject.trim());
    out.push('\n');
    out.push_str(kept.trim());
    out
}

/// Fingerprint of a recipe text: the first 8 bytes of its BLAKE3 hash.
pub fn fingerprint(text: &str) -> u64 {
    let hash = blake3::hash(text.as_bytes());
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&hash.as_bytes()[..8]);
    u64::from_le_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::test_support::fake_model;

    fn cosine(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    }

    #[test]
    fn vectors_are_unit_and_topics_meet_across_languages() {
        let model = fake_model();
        let invoice = model.encode("the invoice for march").expect("vector");
        let norm: f32 = invoice.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
        let facture = model.encode("la facture de mars").expect("vector");
        let flight = model.encode("the flight is cancelled").expect("vector");
        assert!(cosine(&invoice, &facture) > 0.8, "{invoice:?} {facture:?}");
        assert!(cosine(&invoice, &flight) < 0.5);
    }

    #[test]
    fn empty_and_unknown_texts_have_no_vector() {
        let model = fake_model();
        assert_eq!(model.encode(""), None);
        assert_eq!(model.encode("   \n\t"), None);
        // Unknown characters are dropped: only the word boundary piece is left.
        assert_eq!(model.encode("\u{4E2D}\u{6587}"), model.encode("\u{2581}"));
    }

    #[test]
    fn long_texts_are_cut_before_pooling() {
        let model = fake_model();
        let topic = "invoice ".repeat(600);
        let noise = " flight".repeat(600);
        // Past the character cut, the second topic is not seen.
        let long = model.encode(&format!("{topic}{noise}")).expect("vector");
        let alone = model.encode("invoice").expect("vector");
        assert!(cosine(&long, &alone) > 0.99);
    }

    #[test]
    fn quantisation_round_trip_keeps_the_direction() {
        let model = fake_model();
        let v = model.encode("réunion de lancement").expect("vector");
        let q = Embedding::quantize(&v);
        let back: Vec<f32> = q.vector.iter().map(|x| f32::from(*x) * q.scale).collect();
        assert!(cosine(&v, &back) > 0.999);
        assert!((dot_i8(&v, &q.vector, q.scale) - cosine(&v, &back)).abs() < 1e-5);
    }

    #[test]
    fn the_recipe_drops_quotes_and_signatures() {
        let body = "Hello,\n> quoted line\n  >> nested\nThe invoice is attached.\n-- \nJohn\nPhone";
        assert_eq!(
            recipe_text(" Invoice ", body),
            "Invoice\nHello,\nThe invoice is attached."
        );
        let long = "x".repeat(5_000);
        assert_eq!(
            recipe_text("s", &long).chars().count(),
            2 + RECIPE_BODY_CHARS
        );
        assert_eq!(recipe_text("", ""), "\n");
        assert_ne!(fingerprint("a"), fingerprint("b"));
    }
}
