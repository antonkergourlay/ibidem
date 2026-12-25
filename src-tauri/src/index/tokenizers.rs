//! Index tokenizers (spec §4).
//!
//! - `text`: `SimpleTokenizer` → `TruncateLongFilter(64)` → `LowerCaser` → `AsciiFoldingFilter`.
//!   A token that is too long is **truncated** (not removed), at indexing time as at query
//!   time: a hash or an identifier of 64 characters or more stays searchable.
//! - `email`: splits into "chunks" (addresses, words of the name), then emits the whole chunk,
//!   the local part, the domain and the alphanumeric sub-parts, lowercased and folded.
//! - `filename`: full name + alphanumeric sub-parts (extension included).
//! - `label`: each value (a label) is ONE folded token, not split (a label may contain a
//!   comma); its "slug" form (runs of non-alphanumerics → `-`) is added for the Gmail
//!   convention `label:projects-atlas` = `Projects/Atlas`.
//!
//! Custom tokenizers are not persisted by tantivy: `register_all` must be called every time an
//! index is opened or created.

use tantivy::tokenizer::{
    AsciiFoldingFilter, LowerCaser, RawTokenizer, SimpleTokenizer, TextAnalyzer, Token,
    TokenFilter, TokenStream, Tokenizer, TokenizerManager,
};

pub const TEXT_TOKENIZER: &str = "text";
pub const EMAIL_TOKENIZER: &str = "email";
pub const FILENAME_TOKENIZER: &str = "filename";
pub const LABEL_TOKENIZER: &str = "label";

/// Maximum length (bytes) of a free-text token.
const TEXT_TOKEN_MAX_LEN: usize = 64;
/// Maximum length (bytes) of an address / file name / label token.
const LONG_TOKEN_MAX_LEN: usize = 256;

/// Registers the four custom analysers in the index manager.
pub fn register_all(manager: &TokenizerManager) {
    manager.register(TEXT_TOKENIZER, text_analyzer());
    manager.register(EMAIL_TOKENIZER, email_analyzer());
    manager.register(FILENAME_TOKENIZER, filename_analyzer());
    manager.register(LABEL_TOKENIZER, label_analyzer());
}

pub fn text_analyzer() -> TextAnalyzer {
    TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(TruncateLongFilter::limit(TEXT_TOKEN_MAX_LEN))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build()
}

pub fn email_analyzer() -> TextAnalyzer {
    TextAnalyzer::builder(EmailTokenizer)
        .filter(TruncateLongFilter::limit(LONG_TOKEN_MAX_LEN))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build()
}

pub fn filename_analyzer() -> TextAnalyzer {
    TextAnalyzer::builder(FilenameTokenizer)
        .filter(TruncateLongFilter::limit(LONG_TOKEN_MAX_LEN))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build()
}

pub fn label_analyzer() -> TextAnalyzer {
    TextAnalyzer::builder(LabelTokenizer)
        .filter(TruncateLongFilter::limit(LONG_TOKEN_MAX_LEN))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build()
}

/// Truncates tokens longer than `limit` bytes (on a character boundary) instead of removing
/// them like `RemoveLongFilter`: applied at indexing and at query time, a very long term stays
/// searchable instead of becoming "neutral".
#[derive(Clone, Copy, Debug)]
pub struct TruncateLongFilter {
    limit: usize,
}

impl TruncateLongFilter {
    pub fn limit(limit: usize) -> Self {
        TruncateLongFilter {
            limit: limit.max(1),
        }
    }
}

impl TokenFilter for TruncateLongFilter {
    type Tokenizer<T: Tokenizer> = TruncateLongWrapper<T>;

    fn transform<T: Tokenizer>(self, tokenizer: T) -> TruncateLongWrapper<T> {
        TruncateLongWrapper {
            limit: self.limit,
            inner: tokenizer,
        }
    }
}

#[derive(Clone)]
pub struct TruncateLongWrapper<T: Tokenizer> {
    limit: usize,
    inner: T,
}

impl<T: Tokenizer> Tokenizer for TruncateLongWrapper<T> {
    type TokenStream<'a> = TruncateLongStream<T::TokenStream<'a>>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        TruncateLongStream {
            limit: self.limit,
            tail: self.inner.token_stream(text),
        }
    }
}

pub struct TruncateLongStream<S> {
    limit: usize,
    tail: S,
}

impl<S: TokenStream> TokenStream for TruncateLongStream<S> {
    fn advance(&mut self) -> bool {
        if !self.tail.advance() {
            return false;
        }
        let limit = self.limit;
        let text = &mut self.tail.token_mut().text;
        if text.len() > limit {
            let mut end = limit;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
        }
        true
    }

    fn token(&self) -> &Token {
        self.tail.token()
    }

    fn token_mut(&mut self) -> &mut Token {
        self.tail.token_mut()
    }
}

/// "Slug" form of a label: runs of non-alphanumeric characters replaced by a single `-`,
/// without `-` at the edges (`Projects/Atlas` → `Projects-Atlas`).
pub fn label_slug(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut pending_dash = false;
    for c in label.chars() {
        if c.is_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(c);
        } else {
            pending_dash = true;
        }
    }
    out
}

/// Lowercase + ASCII folding of a whole string (not split).
pub fn fold(text: &str) -> String {
    let mut analyzer = TextAnalyzer::builder(RawTokenizer::default())
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();
    let mut stream = analyzer.token_stream(text);
    let mut out = String::new();
    while let Some(token) = stream.next() {
        out.push_str(&token.text);
    }
    out
}

/// Texts of the tokens produced by `analyzer` on `text`, in order.
pub fn tokens_of(analyzer: &mut TextAnalyzer, text: &str) -> Vec<String> {
    let mut stream = analyzer.token_stream(text);
    let mut out = Vec::new();
    while let Some(token) = stream.next() {
        out.push(token.text.clone());
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Chunk splitting (shared between indexing and query)
// ---------------------------------------------------------------------------------------------

/// Joining characters allowed inside a chunk (address, identifier).
fn is_joiner(c: char) -> bool {
    matches!(c, '@' | '.' | '_' | '-' | '+' | '\'')
}

fn is_chunk_char(c: char) -> bool {
    c.is_alphanumeric() || is_joiner(c)
}

/// A chunk of text and its alphanumeric sub-parts (byte ranges in the source text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub range: std::ops::Range<usize>,
    pub parts: Vec<std::ops::Range<usize>>,
    /// Range of the local part (before the first `@`) if it is an address.
    pub local: Option<std::ops::Range<usize>>,
    /// Range of the domain (after the first `@`) if it is an address.
    pub domain: Option<std::ops::Range<usize>>,
    /// Index of the first sub-part belonging to the domain.
    pub domain_first_part: usize,
}

/// Alphanumeric sub-parts of `text[range]`.
fn alnum_parts(text: &str, range: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
    let mut parts = Vec::new();
    let mut start: Option<usize> = None;
    let slice = &text[range.clone()];
    for (i, c) in slice.char_indices() {
        if c.is_alphanumeric() {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            parts.push(range.start + s..range.start + i);
        }
    }
    if let Some(s) = start {
        parts.push(range.start + s..range.end);
    }
    parts
}

/// Removes the leading and trailing joining characters of a range.
fn trim_joiners(text: &str, range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let slice = &text[range.clone()];
    let trimmed_start = slice.trim_start_matches(is_joiner);
    let start = range.start + (slice.len() - trimmed_start.len());
    let trimmed = trimmed_start.trim_end_matches(is_joiner);
    start..start + trimmed.len()
}

/// Splits `text` into chunks separated by any character that is neither alphanumeric nor a
/// joining character (`@ . _ - + '`).
pub fn split_chunks(text: &str) -> Vec<Chunk> {
    let mut raw_ranges = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if is_chunk_char(c) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            raw_ranges.push(s..i);
        }
    }
    if let Some(s) = start {
        raw_ranges.push(s..text.len());
    }

    let mut chunks = Vec::new();
    for raw in raw_ranges {
        let range = trim_joiners(text, raw);
        if range.is_empty() {
            continue;
        }
        let parts = alnum_parts(text, range.clone());
        if parts.is_empty() {
            continue;
        }
        let mut local = None;
        let mut domain = None;
        let mut domain_first_part = parts.len();
        if let Some(at) = text[range.clone()].find('@') {
            let at_abs = range.start + at;
            let l = trim_joiners(text, range.start..at_abs);
            let d = trim_joiners(text, at_abs + 1..range.end);
            if !l.is_empty() && !d.is_empty() {
                domain_first_part = parts
                    .iter()
                    .position(|p| p.start >= d.start)
                    .unwrap_or(parts.len());
                local = Some(l);
                domain = Some(d);
            }
        }
        chunks.push(Chunk {
            range,
            parts,
            local,
            domain,
            domain_first_part,
        });
    }
    chunks
}

fn make_token(text: &str, range: &std::ops::Range<usize>, position: usize) -> Token {
    Token {
        offset_from: range.start,
        offset_to: range.end,
        position,
        text: text[range.clone()].to_string(),
        position_length: 1,
    }
}

/// Stream of precomputed tokens.
pub struct VecTokenStream {
    tokens: Vec<Token>,
    cursor: Option<usize>,
    empty: Token,
}

impl VecTokenStream {
    fn new(tokens: Vec<Token>) -> Self {
        VecTokenStream {
            tokens,
            cursor: None,
            empty: Token::default(),
        }
    }
}

impl TokenStream for VecTokenStream {
    fn advance(&mut self) -> bool {
        let next = self.cursor.map_or(0, |c| c.saturating_add(1));
        self.cursor = Some(next);
        next < self.tokens.len()
    }

    fn token(&self) -> &Token {
        match self.cursor {
            Some(c) if c < self.tokens.len() => &self.tokens[c],
            _ => &self.empty,
        }
    }

    fn token_mut(&mut self) -> &mut Token {
        match self.cursor {
            Some(c) if c < self.tokens.len() => &mut self.tokens[c],
            _ => &mut self.empty,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// email
// ---------------------------------------------------------------------------------------------

/// Tokenizer of the address fields (`from`, `to`, `cc`, `bcc`).
///
/// For `Jean Dupont <Jean.Dupont@Example.com>` (before lowercasing/folding) it emits:
/// `Jean`@0, `Dupont`@1, `Jean.Dupont@Example.com`@2, `Jean.Dupont`@2, `Jean`@2, `Dupont`@3,
/// `Example.com`@4, `Example`@4, `com`@5. Positions are non-decreasing, so phrases
/// (`"jean dupont"`, `"dupont example com"`) work.
#[derive(Clone, Copy, Debug, Default)]
pub struct EmailTokenizer;

impl Tokenizer for EmailTokenizer {
    type TokenStream<'a> = VecTokenStream;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> VecTokenStream {
        let mut tokens = Vec::new();
        let mut position = 0usize;
        for chunk in split_chunks(text) {
            if chunk.parts.len() == 1 {
                tokens.push(make_token(text, &chunk.parts[0], position));
                position += 1;
                continue;
            }
            tokens.push(make_token(text, &chunk.range, position));
            if let Some(local) = &chunk.local {
                let local_parts = chunk.domain_first_part;
                if local_parts > 1 {
                    tokens.push(make_token(text, local, position));
                }
            }
            let domain_multi = chunk.parts.len().saturating_sub(chunk.domain_first_part) > 1;
            for (i, part) in chunk.parts.iter().enumerate() {
                if i == chunk.domain_first_part
                    && domain_multi
                    && let Some(domain) = &chunk.domain
                {
                    tokens.push(make_token(text, domain, position + i));
                }
                tokens.push(make_token(text, part, position + i));
            }
            position += chunk.parts.len();
        }
        VecTokenStream::new(tokens)
    }
}

// ---------------------------------------------------------------------------------------------
// filename
// ---------------------------------------------------------------------------------------------

/// Tokenizer of attachment names: full name (trimmed) @0 then alphanumeric sub-parts @0, @1, …
/// (the extension is the last sub-part).
#[derive(Clone, Copy, Debug, Default)]
pub struct FilenameTokenizer;

impl Tokenizer for FilenameTokenizer {
    type TokenStream<'a> = VecTokenStream;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> VecTokenStream {
        let mut tokens = Vec::new();
        let trimmed = text.trim();
        let start = text.len() - text.trim_start().len();
        let full = start..start + trimmed.len();
        let parts = alnum_parts(text, full.clone());
        if parts.is_empty() {
            return VecTokenStream::new(tokens);
        }
        let single_part_is_full = parts.len() == 1 && parts[0] == full;
        if !single_part_is_full {
            tokens.push(make_token(text, &full, 0));
        }
        for (i, part) in parts.iter().enumerate() {
            tokens.push(make_token(text, part, i));
        }
        VecTokenStream::new(tokens)
    }
}

// ---------------------------------------------------------------------------------------------
// label
// ---------------------------------------------------------------------------------------------

/// Tokenizer of labels: the whole value (trimmed) is one token, followed by its slug form if
/// it differs (same position: they are two spellings of the same label).
#[derive(Clone, Copy, Debug, Default)]
pub struct LabelTokenizer;

impl Tokenizer for LabelTokenizer {
    type TokenStream<'a> = VecTokenStream;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> VecTokenStream {
        let lead = text.len() - text.trim_start().len();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return VecTokenStream::new(Vec::new());
        }
        let range = lead..lead + trimmed.len();
        let whole = make_token(text, &range, 0);
        let slug = label_slug(trimmed);
        let mut tokens = vec![whole];
        if !slug.is_empty() && slug != trimmed {
            tokens.push(Token {
                offset_from: range.start,
                offset_to: range.end,
                position: 0,
                text: slug,
                position_length: 1,
            });
        }
        VecTokenStream::new(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens_with_pos(analyzer: &mut TextAnalyzer, text: &str) -> Vec<(String, usize)> {
        let mut stream = analyzer.token_stream(text);
        let mut out = Vec::new();
        while let Some(t) = stream.next() {
            out.push((t.text.clone(), t.position));
        }
        out
    }

    #[test]
    fn text_tokenizer_lowercases_and_folds() {
        let mut a = text_analyzer();
        assert_eq!(
            tokens_of(&mut a, "Réunion de l'ÉTÉ"),
            vec!["reunion", "de", "l", "ete"]
        );
    }

    #[test]
    fn text_tokenizer_truncates_long_tokens() {
        let mut a = text_analyzer();
        let long = "a".repeat(80);
        assert_eq!(
            tokens_of(&mut a, &format!("short {long} end")),
            vec!["short", &long[..TEXT_TOKEN_MAX_LEN], "end"]
        );
    }

    #[test]
    fn email_tokenizer_emits_name_address_and_subparts() {
        let mut a = email_analyzer();
        let toks = tokens_of(&mut a, "Jean Dupont <Jean.Dupont@Example.com>");
        for expected in [
            "jean",
            "dupont",
            "jean.dupont@example.com",
            "jean.dupont",
            "example.com",
            "example",
        ] {
            assert!(
                toks.contains(&expected.to_string()),
                "missing {expected}: {toks:?}"
            );
        }
        assert!(toks.iter().all(|t| t.chars().all(|c| !c.is_uppercase())));
    }

    #[test]
    fn email_tokenizer_positions_are_non_decreasing() {
        let mut a = email_analyzer();
        let toks = tokens_with_pos(&mut a, "Jean Dupont <jean.dupont@mail.example.com>, a@b.fr");
        let positions: Vec<usize> = toks.iter().map(|(_, p)| *p).collect();
        assert!(positions.windows(2).all(|w| w[0] <= w[1]), "{toks:?}");
        // The words of the name are consecutive (phrases possible).
        assert_eq!(toks[0], ("jean".to_string(), 0));
        assert_eq!(toks[1], ("dupont".to_string(), 1));
    }

    #[test]
    fn email_tokenizer_folds_accents_in_names() {
        let mut a = email_analyzer();
        let toks = tokens_of(&mut a, "Hélène Müller <helene@exemple.fr>");
        assert!(toks.contains(&"helene".to_string()));
        assert!(toks.contains(&"muller".to_string()));
        assert!(toks.contains(&"exemple.fr".to_string()));
    }

    #[test]
    fn filename_tokenizer_full_name_parts_and_extension() {
        let mut a = filename_analyzer();
        let toks = tokens_of(&mut a, "Report_Final 2024.PDF");
        assert_eq!(toks[0], "report_final 2024.pdf");
        for expected in ["report", "final", "2024", "pdf"] {
            assert!(
                toks.contains(&expected.to_string()),
                "missing {expected}: {toks:?}"
            );
        }
    }

    #[test]
    fn label_tokenizer_keeps_the_whole_label_and_its_slug() {
        let mut a = label_analyzer();
        assert_eq!(
            tokens_of(&mut a, " Catégorie: Réseaux sociaux "),
            vec!["categorie: reseaux sociaux", "categorie-reseaux-sociaux"]
        );
        assert_eq!(
            tokens_of(&mut a, "Projects, personal"),
            vec!["projects, personal", "projects-personal"]
        );
        assert_eq!(tokens_of(&mut a, "Inbox"), vec!["inbox"]);
        assert!(tokens_of(&mut a, "  ").is_empty());
        assert_eq!(label_slug("--Projects//Atlas--"), "Projects-Atlas");
        assert_eq!(label_slug("/"), "");
    }

    #[test]
    fn long_tokens_are_truncated_not_dropped() {
        let mut a = text_analyzer();
        let sha = "0123456789abcdef".repeat(4);
        assert_eq!(
            tokens_of(&mut a, &sha),
            vec![sha[..TEXT_TOKEN_MAX_LEN].to_string()]
        );
        let long = format!("ok {}", "é".repeat(40));
        let tokens = tokens_of(&mut a, &long);
        assert_eq!(tokens.len(), 2);
        assert!(tokens[1].chars().all(|c| c == 'e') && !tokens[1].is_empty());
    }

    #[test]
    fn fold_lowercases_and_folds_whole_string() {
        assert_eq!(fold("Réseaux Sociaux"), "reseaux sociaux");
    }

    #[test]
    fn split_chunks_detects_address_parts() {
        let text = "x <Jean.Dupont@Example.com>";
        let chunks = split_chunks(text);
        assert_eq!(chunks.len(), 2);
        let c = &chunks[1];
        assert_eq!(&text[c.range.clone()], "Jean.Dupont@Example.com");
        assert_eq!(c.local.clone().map(|r| &text[r]), Some("Jean.Dupont"));
        assert_eq!(c.domain.clone().map(|r| &text[r]), Some("Example.com"));
        assert_eq!(c.domain_first_part, 2);
    }

    #[test]
    fn tokenizers_never_panic_on_odd_input() {
        let inputs = [
            "",
            " ",
            "@",
            "@@..",
            "a@",
            "@b",
            ",,,",
            "é@ü.",
            "\u{0}<>\u{fffd}",
            "-.-",
        ];
        for input in inputs {
            let _ = tokens_of(&mut email_analyzer(), input);
            let _ = tokens_of(&mut filename_analyzer(), input);
            let _ = tokens_of(&mut label_analyzer(), input);
            let _ = tokens_of(&mut text_analyzer(), input);
        }
    }
}
