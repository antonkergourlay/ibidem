//! Compact Unigram tokenizer reproducing the `tokenizers` crate 0.23.2 for the pinned
//! `tokenizer.json` of the model, with a fraction of its memory (the 500,353 pieces live in a
//! `tantivy_fst::Map` of about 5 MB instead of a trie of hash maps).
//!
//! Supported constructs (anything else is `model_unreadable`): normalizers `Sequence`
//! (flattened), `Precompiled` (walked by extended grapheme clusters exactly as
//! `tokenizers::normalizers::precompiled`), `Replace` (string or regex pattern, literal content)
//! and `Strip`; pre-tokenizer `Metaspace` (`prepend_scheme` `always`, `split: false`); model
//! `Unigram` without byte fallback; added tokens that are not normalised and have no strip or
//! single-word rule. As in the `tokenizers` crate, the added tokens (`[PAD]`, `[UNK]`) are cut out
//! of the raw text first (leftmost, longest), and each piece of text between them is normalised
//! and tokenised on its own. Encoding is `Unigram::encode_optimized` (Viterbi over the pieces,
//! unknown characters fused into one `[UNK]`).

use std::path::Path;

use base64::Engine as _;
use serde::Deserialize;
use tantivy_fst::{Map, MapBuilder};
use unicode_segmentation::UnicodeSegmentation;

use super::unreadable;
use crate::error::Result;

/// Penalty of an unknown character below the lowest piece score (sentencepiece `kUnkPenalty`).
const UNK_PENALTY: f64 = 10.0;
/// Size limit of a compiled normaliser regex.
const REGEX_SIZE_LIMIT: usize = 1 << 20;

enum Normalizer {
    Precompiled(spm_precompiled::Precompiled),
    ReplaceString {
        pattern: String,
        content: String,
    },
    ReplaceRegex {
        regex: regex::Regex,
        content: String,
    },
    Strip {
        left: bool,
        right: bool,
    },
}

impl Normalizer {
    fn apply(&self, text: String) -> String {
        match self {
            Normalizer::Precompiled(map) => precompiled(map, &text),
            Normalizer::ReplaceString { pattern, content } => {
                if pattern.is_empty() {
                    text
                } else {
                    text.replace(pattern.as_str(), content)
                }
            }
            Normalizer::ReplaceRegex { regex, content } => regex
                .replace_all(&text, regex::NoExpand(content))
                .into_owned(),
            Normalizer::Strip { left, right } => {
                let mut s = text.as_str();
                if *left {
                    s = s.trim_start_matches(char::is_whitespace);
                }
                if *right {
                    s = s.trim_end_matches(char::is_whitespace);
                }
                if s.len() == text.len() {
                    text
                } else {
                    s.to_string()
                }
            }
        }
    }
}

/// `tokenizers::normalizers::Precompiled::normalize`: a grapheme cluster shorter than 6 bytes
/// is replaced as a whole when the charsmap has it, otherwise each character is replaced (or
/// kept) on its own.
fn precompiled(map: &spm_precompiled::Precompiled, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for grapheme in text.graphemes(true) {
        if grapheme.len() < 6
            && let Some(norm) = map.transform(grapheme)
        {
            out.push_str(norm);
            continue;
        }
        for (i, c) in grapheme.char_indices() {
            let part = &grapheme[i..i + c.len_utf8()];
            match map.transform(part) {
                Some(norm) => out.push_str(norm),
                None => out.push(c),
            }
        }
    }
    out
}

#[derive(Deserialize)]
struct AddedToken {
    id: u32,
    content: String,
    #[serde(default)]
    single_word: bool,
    #[serde(default)]
    lstrip: bool,
    #[serde(default)]
    rstrip: bool,
    #[serde(default)]
    normalized: bool,
}

#[derive(Deserialize)]
struct TokenizerFile {
    #[serde(default)]
    added_tokens: Vec<AddedToken>,
    normalizer: Option<serde_json::Value>,
    pre_tokenizer: serde_json::Value,
    model: ModelFile,
}

#[derive(Deserialize)]
struct ModelFile {
    #[serde(rename = "type")]
    kind: String,
    unk_id: Option<usize>,
    vocab: Vec<(String, f64)>,
    #[serde(default)]
    byte_fallback: bool,
}

/// Unigram tokenizer of the model.
pub struct Tokenizer {
    /// Added tokens (content, id), longest first.
    added: Vec<(String, u32)>,
    normalizers: Vec<Normalizer>,
    replacement: char,
    /// Piece bytes → id (the last id of a duplicated piece, like `token_to_ids`).
    pieces: Map<Vec<u8>>,
    scores: Vec<f64>,
    min_score: f64,
    unk_id: u32,
}

impl std::fmt::Debug for Tokenizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokenizer")
            .field("pieces", &self.scores.len())
            .finish()
    }
}

fn flatten(value: &serde_json::Value, out: &mut Vec<Normalizer>) -> Result<()> {
    let kind = value
        .get("type")
        .and_then(|t| t.as_str())
        .ok_or_else(unreadable)?;
    let str_field = |name: &str| -> Result<String> {
        value
            .get(name)
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(unreadable)
    };
    match kind {
        "Sequence" => {
            let list = value
                .get("normalizers")
                .and_then(|v| v.as_array())
                .ok_or_else(unreadable)?;
            for item in list {
                flatten(item, out)?;
            }
        }
        "Precompiled" => {
            let encoded = str_field("precompiled_charsmap")?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded.as_bytes())
                .map_err(|_| unreadable())?;
            let map = spm_precompiled::Precompiled::from(&bytes).map_err(|_| unreadable())?;
            out.push(Normalizer::Precompiled(map));
        }
        "Replace" => {
            let content = str_field("content")?;
            let pattern = value.get("pattern").ok_or_else(unreadable)?;
            if let Some(s) = pattern.get("String").and_then(|v| v.as_str()) {
                out.push(Normalizer::ReplaceString {
                    pattern: s.to_string(),
                    content,
                });
            } else if let Some(r) = pattern.get("Regex").and_then(|v| v.as_str()) {
                let regex = regex::RegexBuilder::new(r)
                    .size_limit(REGEX_SIZE_LIMIT)
                    .build()
                    .map_err(|_| unreadable())?;
                out.push(Normalizer::ReplaceRegex { regex, content });
            } else {
                return Err(unreadable());
            }
        }
        "Strip" => {
            let flag = |name: &str| value.get(name).and_then(|v| v.as_bool());
            out.push(Normalizer::Strip {
                left: flag("strip_left").ok_or_else(unreadable)?,
                right: flag("strip_right").ok_or_else(unreadable)?,
            });
        }
        _ => return Err(unreadable()),
    }
    Ok(())
}

impl Tokenizer {
    /// Reads and checks the `tokenizer.json` at `path`.
    pub fn load(path: &Path) -> Result<Tokenizer> {
        let bytes = std::fs::read(path).map_err(|_| unreadable())?;
        Self::from_json(&bytes)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Tokenizer> {
        let file: TokenizerFile = serde_json::from_slice(bytes).map_err(|_| unreadable())?;
        let mut normalizers = Vec::new();
        if let Some(n) = file.normalizer.as_ref().filter(|n| !n.is_null()) {
            flatten(n, &mut normalizers)?;
        }
        let pre = &file.pre_tokenizer;
        let replacement = match (
            pre.get("type").and_then(|v| v.as_str()),
            pre.get("replacement").and_then(|v| v.as_str()),
            pre.get("prepend_scheme").and_then(|v| v.as_str()),
            pre.get("split").and_then(|v| v.as_bool()),
        ) {
            (Some("Metaspace"), Some(r), Some("always"), Some(false)) => {
                let mut chars = r.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => c,
                    _ => return Err(unreadable()),
                }
            }
            _ => return Err(unreadable()),
        };
        let mut added = Vec::with_capacity(file.added_tokens.len());
        for token in file.added_tokens {
            if token.single_word
                || token.lstrip
                || token.rstrip
                || token.normalized
                || token.content.is_empty()
                || token.id as usize >= file.model.vocab.len()
            {
                return Err(unreadable());
            }
            added.push((token.content, token.id));
        }
        added.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        let model = file.model;
        let unk_id = model.unk_id.ok_or_else(unreadable)?;
        if model.kind != "Unigram"
            || model.byte_fallback
            || model.vocab.is_empty()
            || unk_id >= model.vocab.len()
            || model.vocab.len() > u32::MAX as usize
            || model.vocab.iter().any(|(_, s)| !s.is_finite())
        {
            return Err(unreadable());
        }
        let min_score = model
            .vocab
            .iter()
            .map(|(_, s)| *s)
            .fold(f64::INFINITY, f64::min);
        let scores: Vec<f64> = model.vocab.iter().map(|(_, s)| *s).collect();
        let mut entries: Vec<(Vec<u8>, u64)> = model
            .vocab
            .into_iter()
            .enumerate()
            .map(|(id, (piece, _))| (piece.into_bytes(), id as u64))
            .collect();
        // Sorted by piece then id: of duplicated pieces the last id is kept.
        entries.sort_unstable();
        let mut builder = MapBuilder::memory();
        let mut i = 0;
        while i < entries.len() {
            let mut j = i;
            while j + 1 < entries.len() && entries[j + 1].0 == entries[i].0 {
                j += 1;
            }
            if !entries[i].0.is_empty() {
                builder
                    .insert(&entries[j].0, entries[j].1)
                    .map_err(|_| unreadable())?;
            }
            i = j + 1;
        }
        let fst = builder.into_inner().map_err(|_| unreadable())?;
        let pieces = Map::from_bytes(fst).map_err(|_| unreadable())?;
        Ok(Tokenizer {
            added,
            normalizers,
            replacement,
            pieces,
            scores,
            min_score,
            unk_id: unk_id as u32,
        })
    }

    /// Id of the unknown token (`[UNK]`).
    pub fn unk_id(&self) -> u32 {
        self.unk_id
    }

    /// Normalised text (the normalizers in order).
    pub fn normalize(&self, text: &str) -> String {
        let mut s = text.to_string();
        for n in &self.normalizers {
            s = n.apply(s);
        }
        s
    }

    /// Token ids of `text` (`Tokenizer::encode(text, false)` of the `tokenizers` crate).
    pub fn encode(&self, text: &str) -> Vec<u32> {
        let mut ids = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            match self.next_added(rest) {
                Some((at, len, id)) => {
                    self.encode_piece(&rest[..at], &mut ids);
                    ids.push(id);
                    rest = &rest[at + len..];
                }
                None => {
                    self.encode_piece(rest, &mut ids);
                    break;
                }
            }
        }
        ids
    }

    /// Leftmost added token of `text` (the longest at that place): `(byte offset, length, id)`.
    fn next_added(&self, text: &str) -> Option<(usize, usize, u32)> {
        if self.added.is_empty() {
            return None;
        }
        for (at, _) in text.char_indices() {
            let tail = &text[at..];
            if let Some((content, id)) = self
                .added
                .iter()
                .find(|(c, _)| tail.starts_with(c.as_str()))
            {
                return Some((at, content.len(), *id));
            }
        }
        None
    }

    /// Normalises and tokenises a piece of text without added tokens, appending its ids.
    fn encode_piece(&self, text: &str, ids: &mut Vec<u32>) {
        if text.is_empty() {
            return;
        }
        let normalized = self.normalize(text);
        if normalized.is_empty() {
            return;
        }
        let mut sentence = String::with_capacity(normalized.len() + 3);
        if !normalized.starts_with(self.replacement) {
            sentence.push(self.replacement);
        }
        for c in normalized.chars() {
            sentence.push(if c == ' ' { self.replacement } else { c });
        }
        ids.extend(self.viterbi(&sentence));
    }

    /// `Unigram::encode_optimized` followed by the id lookup of `Unigram::tokenize`.
    fn viterbi(&self, sentence: &str) -> Vec<u32> {
        #[derive(Clone, Copy)]
        struct Best {
            id: u32,
            score: f64,
            /// Start of the piece ending here; `usize::MAX` when not reached yet.
            start: usize,
        }
        let bytes = sentence.as_bytes();
        let size = bytes.len();
        let unk_score = self.min_score - UNK_PENALTY;
        let mut best = vec![
            Best {
                id: 0,
                score: 0.0,
                start: usize::MAX,
            };
            size + 1
        ];
        let fst = self.pieces.as_fst();
        let mut start = 0;
        while start < size {
            let base = best[start].score;
            let char_len = sentence[start..].chars().next().map_or(1, char::len_utf8);
            let mut single = false;
            let mut node = fst.root();
            let mut out = tantivy_fst::raw::Output::zero();
            for (offset, b) in bytes[start..].iter().enumerate() {
                let Some(i) = node.find_input(*b) else { break };
                let t = node.transition(i);
                out = out.cat(t.out);
                node = fst.node(t.addr);
                if !node.is_final() {
                    continue;
                }
                let id = out.cat(node.final_output()).value() as usize;
                let len = offset + 1;
                let end = start + len;
                let score = self.scores.get(id).copied().unwrap_or(unk_score) + base;
                let target = &mut best[end];
                if target.start == usize::MAX || score > target.score {
                    *target = Best {
                        id: id as u32,
                        score,
                        start,
                    };
                }
                if len == char_len {
                    single = true;
                }
            }
            if !single {
                let end = start + char_len;
                let score = unk_score + base;
                let target = &mut best[end];
                if target.start == usize::MAX || score > target.score {
                    *target = Best {
                        id: self.unk_id,
                        score,
                        start,
                    };
                }
            }
            start += char_len;
        }
        // Backtrack; consecutive unknown pieces fuse into one string, then every piece is
        // looked up again (a fused string that is a piece gets its id, as in `tokenize`).
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut end = size;
        let mut unk_end: Option<usize> = None;
        while end > 0 {
            let node = best[end];
            let start = if node.start == usize::MAX {
                0
            } else {
                node.start
            };
            if node.id == self.unk_id {
                unk_end.get_or_insert(end);
            } else {
                if let Some(e) = unk_end.take() {
                    spans.push((end, e));
                }
                spans.push((start, end));
            }
            end = start;
        }
        if let Some(e) = unk_end {
            spans.push((0, e));
        }
        spans.reverse();
        spans
            .into_iter()
            .map(|(s, e)| {
                self.pieces
                    .get(&bytes[s..e])
                    .map_or(self.unk_id, |id| id as u32)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::test_support::fixtures;

    fn texts() -> Vec<String> {
        serde_json::from_slice(&std::fs::read(fixtures().join("mini-texts.json")).expect("texts"))
            .expect("json")
    }

    fn expected(name: &str) -> Vec<Vec<u32>> {
        serde_json::from_slice(&std::fs::read(fixtures().join(name)).expect("ids")).expect("json")
    }

    fn check(tokenizer: &Tokenizer, ids: &str) {
        for (text, want) in texts().iter().zip(expected(ids)) {
            assert_eq!(tokenizer.encode(text), want, "{text:?}");
        }
    }

    #[test]
    fn the_mini_tokenizer_matches_the_tokenizers_crate() {
        let tokenizer = Tokenizer::load(&fixtures().join("tokenizer-mini.json")).expect("load");
        check(&tokenizer, "expected-ids.json");
    }

    #[test]
    fn the_fake_tokenizer_matches_the_tokenizers_crate() {
        let tokenizer = Tokenizer::load(&fixtures().join("fake/tokenizer.json")).expect("load");
        check(&tokenizer, "expected-ids-fake.json");
    }

    /// Full pinned tokenizer: `MBOX_VIEWER_MODEL_DIR=<folder with tokenizer.json> cargo test
    /// full_tokenizer -- --ignored`.
    #[test]
    #[ignore = "needs the installed model (MBOX_VIEWER_MODEL_DIR)"]
    fn the_full_tokenizer_matches_the_tokenizers_crate() {
        let dir = std::env::var_os("MBOX_VIEWER_MODEL_DIR").expect("MBOX_VIEWER_MODEL_DIR");
        let tokenizer =
            Tokenizer::load(&std::path::PathBuf::from(dir).join("tokenizer.json")).expect("load");
        check(&tokenizer, "expected-ids-full.json");
    }

    #[test]
    fn normalisation_isolates_punctuation_and_collapses_spaces() {
        let tokenizer = Tokenizer::load(&fixtures().join("tokenizer-mini.json")).expect("load");
        assert_eq!(
            tokenizer.normalize("  Hello,   world!  "),
            "Hello , world !"
        );
        // NFKC through the charsmap.
        assert_eq!(tokenizer.normalize("\u{FB01}x"), "fix");
        assert!(tokenizer.encode("   ").is_empty());
    }

    #[test]
    fn unsupported_constructs_are_refused() {
        let base: serde_json::Value = serde_json::from_slice(
            &std::fs::read(fixtures().join("fake/tokenizer.json")).expect("fake"),
        )
        .expect("json");
        let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
            let mut v = base.clone();
            f(&mut v);
            Tokenizer::from_json(&serde_json::to_vec(&v).expect("json"))
        };
        assert!(mutate(&|_| {}).is_ok());
        let refused: [&dyn Fn(&mut serde_json::Value); 6] = [
            &|v| v["model"]["type"] = "BPE".into(),
            &|v| v["model"]["byte_fallback"] = true.into(),
            &|v| v["model"]["unk_id"] = 100_000.into(),
            &|v| v["pre_tokenizer"]["split"] = true.into(),
            &|v| v["normalizer"]["normalizers"][0] = serde_json::json!({"type": "Lowercase"}),
            &|v| v["normalizer"]["normalizers"][1]["pattern"] = serde_json::json!({"Regex": "("}),
        ];
        for f in refused {
            let err = mutate(f).expect_err("refused");
            assert_eq!(
                err.code(),
                Some(crate::messages::ErrorCode::ModelUnreadable)
            );
        }
        assert!(Tokenizer::from_json(b"not json").is_err());
    }
}
