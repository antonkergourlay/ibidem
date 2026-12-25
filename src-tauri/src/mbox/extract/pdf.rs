//! PDF text: lopdf (pure Rust) reads the file structure, `pdf_text` reads the page content
//! streams.
//!
//! Every cost is bounded for the whole document, not only per stream:
//! - Object streams are unpacked by a load filter ([`load_filter`]) under a shared decompression
//!   budget ([`OBJECT_STREAM_BUDGET`]) and a member count ([`MAX_OBJECT_STREAM_MEMBERS`]); each
//!   member is parsed on its own slice, so the parse is linear in the decompressed size.
//! - Page contents and font maps draw on one document budget ([`DOCUMENT_BUDGET`]); one page
//!   decodes at most [`MAX_PAGE_CONTENT`] bytes, and a content stream shared by several pages is
//!   read once.
//! - The content streams are read by a streaming lexer that keeps no list of operations and
//!   reads the clock as it goes (`Sink::tick`).
//! - Encrypted documents (read only when they open with the empty user password) are refused
//!   when they hold more than [`MAX_ENCRYPTED_OBJECT_STREAMS`] object streams, because lopdf
//!   unpacks those itself.
//!
//! Text drawn inside form XObjects and scanned pages (images) is not extracted.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use lopdf::{
    DecompressError, Dictionary, Document, Encoding, Error as PdfError, LoadOptions, Object,
    ObjectId, ObjectStream, Stream,
};

use super::pdf_text::{FontMetrics, Fonts, PageReader};
use super::sink::Sink;
use super::{ReadError, ReadResult};

/// Decompressed bytes allowed for one document: object streams, page contents and font maps.
pub(crate) const DOCUMENT_BUDGET: usize = 64 * 1024 * 1024;
/// Part of [`DOCUMENT_BUDGET`] that object streams may use.
const OBJECT_STREAM_BUDGET: usize = 32 * 1024 * 1024;
/// Maximum decompressed size of a stream decoded by lopdf itself (cross-reference streams, and
/// the object streams of encrypted documents).
const MAX_STREAM_BYTES: usize = 4 * 1024 * 1024;
/// Maximum decompressed content of one page.
pub(crate) const MAX_PAGE_CONTENT: usize = 4 * 1024 * 1024;
/// Maximum decompressed size of one font map (`/ToUnicode` or an embedded `/Encoding` CMap).
const MAX_FONT_MAP: usize = 1024 * 1024;
/// Maximum number of pages read.
const MAX_PAGES: usize = 2_000;
/// Maximum number of top-level objects kept by the load.
const MAX_OBJECTS: usize = 500_000;
/// Maximum number of objects unpacked from all the object streams of a document.
const MAX_OBJECT_STREAM_MEMBERS: usize = 200_000;
/// Encrypted documents with more object streams than this are not read.
const MAX_ENCRYPTED_OBJECT_STREAMS: usize = 16;
/// Maximum number of distinct fonts resolved per document.
const MAX_FONTS: usize = 256;
/// Objects loaded between two clock readings of the load filter.
const OBJECTS_PER_CLOCK_CHECK: usize = 256;

pub(crate) fn read(bytes: &[u8], sink: &mut Sink) -> ReadResult {
    let loaded = load(bytes, sink.deadline())?;
    if loaded.truncated {
        sink.mark_truncated();
    }
    let document = loaded.document;
    if document.is_encrypted() {
        return Err(ReadError("encrypted PDF".into()));
    }
    let mut budget = DOCUMENT_BUDGET.saturating_sub(loaded.used);
    let pages = document.get_pages();
    if pages.len() > MAX_PAGES {
        sink.mark_truncated();
    }
    let mut fonts = FontCache::default();
    let mut seen_contents: HashSet<ObjectId> = HashSet::new();
    for page_id in pages.values().take(MAX_PAGES) {
        if sink.check_clock() {
            break;
        }
        if budget == 0 {
            sink.mark_truncated();
            break;
        }
        read_page(
            &document,
            *page_id,
            &mut fonts,
            &mut seen_contents,
            &mut budget,
            sink,
        );
        if sink.stopped() {
            break;
        }
        sink.newline();
    }
    Ok(())
}

/// Text of one page: its content streams (each decoded once per document) read in order with
/// one text state.
fn read_page<'d>(
    document: &'d Document,
    page_id: ObjectId,
    fonts: &mut FontCache<'d>,
    seen_contents: &mut HashSet<ObjectId>,
    budget: &mut usize,
    sink: &mut Sink,
) {
    let page_fonts = document.get_page_fonts(page_id).unwrap_or_default();
    let mut reader = PageReader::new();
    let mut page_used = 0usize;
    for content_id in document.get_page_contents(page_id) {
        if !seen_contents.insert(content_id) {
            continue;
        }
        let Ok(stream) = document.get_object(content_id).and_then(Object::as_stream) else {
            continue;
        };
        let room = MAX_PAGE_CONTENT.saturating_sub(page_used).min(*budget);
        let data = match stream.decompressed_content_with_limit(room) {
            Ok(data) => data,
            Err(e) => {
                if is_limit(&e) {
                    sink.mark_truncated();
                }
                log::debug!("PDF content stream {content_id:?} not read: {e}");
                continue;
            }
        };
        page_used += data.len();
        *budget = budget.saturating_sub(data.len());
        let mut page = PageFonts {
            document,
            page_fonts: &page_fonts,
            cache: fonts,
            budget,
        };
        reader.read(&data, &mut page, sink);
        if sink.stopped() {
            return;
        }
    }
    reader.finish(sink);
}

/// Fonts of one page, resolved through the document cache.
struct PageFonts<'p, 'd> {
    document: &'d Document,
    page_fonts: &'p BTreeMap<Vec<u8>, &'d Dictionary>,
    cache: &'p mut FontCache<'d>,
    budget: &'p mut usize,
}

impl Fonts for PageFonts<'_, '_> {
    fn select(&mut self, name: &[u8], sink: &mut Sink) -> Option<usize> {
        let dict = *self.page_fonts.get(name)?;
        self.cache.resolve(self.document, dict, self.budget, sink)
    }

    fn decode(&self, font: usize, bytes: &[u8]) -> Option<String> {
        let encoding = self.cache.fonts.get(font)?.encoding.as_ref()?;
        encoding.bytes_to_string(bytes).ok()
    }

    fn metrics(&self, font: usize) -> Option<&FontMetrics> {
        self.cache.fonts.get(font).map(|f| &f.metrics)
    }
}

fn is_limit(error: &PdfError) -> bool {
    matches!(
        error,
        PdfError::Decompress(DecompressError::MemoryLimitExceeded { .. })
    )
}

// ------------------------------------------------------------------ fonts

struct Font<'d> {
    /// `None`: the text drawn with this font is skipped (unreadable or too large font map).
    encoding: Option<Encoding<'d>>,
    metrics: FontMetrics,
}

/// Fonts resolved once per document, keyed by the address of their dictionary (the document is
/// not modified while it is read, so the address is stable).
#[derive(Default)]
struct FontCache<'d> {
    by_dict: HashMap<usize, usize>,
    fonts: Vec<Font<'d>>,
}

impl<'d> FontCache<'d> {
    fn resolve(
        &mut self,
        document: &'d Document,
        dict: &'d Dictionary,
        budget: &mut usize,
        sink: &mut Sink,
    ) -> Option<usize> {
        let key = std::ptr::from_ref(dict) as usize;
        if let Some(index) = self.by_dict.get(&key) {
            return Some(*index);
        }
        if self.fonts.len() >= MAX_FONTS {
            sink.mark_truncated();
            return None;
        }
        let font = Font {
            encoding: font_encoding(document, dict, budget, sink),
            metrics: FontMetrics::of(document, dict),
        };
        self.fonts.push(font);
        let index = self.fonts.len() - 1;
        self.by_dict.insert(key, index);
        Some(index)
    }
}

/// Encoding of a font, its embedded maps charged to the document budget.
fn font_encoding<'d>(
    document: &'d Document,
    dict: &'d Dictionary,
    budget: &mut usize,
    sink: &mut Sink,
) -> Option<Encoding<'d>> {
    for key in [&b"ToUnicode"[..], b"Encoding"] {
        let Ok(stream) = dict.get_deref(key, document).and_then(Object::as_stream) else {
            continue;
        };
        match stream.decompressed_content_with_limit(MAX_FONT_MAP.min(*budget)) {
            Ok(data) => *budget = budget.saturating_sub(data.len()),
            Err(e) => {
                if is_limit(&e) {
                    sink.mark_truncated();
                }
                log::debug!("PDF font map not read: {e}");
                return None;
            }
        }
    }
    dict.get_font_encoding_with_limit(document, MAX_FONT_MAP)
        .ok()
}

// ------------------------------------------------------------------ bounded load

struct Loaded {
    document: Document,
    /// Decompressed bytes used by the object streams.
    used: usize,
    /// A bound or the deadline cut the load.
    truncated: bool,
}

/// State of the load filter. lopdf takes a plain `fn` as filter and, without its `rayon`
/// feature (disabled here), loads on the calling thread: the state lives in a thread local set
/// for the duration of one load.
struct LoadState {
    deadline: Instant,
    used: usize,
    members: usize,
    objects: usize,
    /// The deadline or the object count was reached: every further object is dropped.
    stopped: bool,
    truncated: bool,
    unpacked: Vec<(ObjectId, Object)>,
}

thread_local! {
    static LOAD: RefCell<Option<LoadState>> = const { RefCell::new(None) };
}

/// Clears the thread local state, also when a parser panics.
struct LoadGuard;

impl Drop for LoadGuard {
    fn drop(&mut self) {
        LOAD.with(|cell| {
            if let Ok(mut slot) = cell.try_borrow_mut() {
                *slot = None;
            }
        });
    }
}

fn load(bytes: &[u8], deadline: Instant) -> Result<Loaded, ReadError> {
    let encrypted = memchr::memmem::find(bytes, b"/Encrypt").is_some();
    if encrypted
        && memchr::memmem::find_iter(bytes, b"/ObjStm").count() > MAX_ENCRYPTED_OBJECT_STREAMS
    {
        return Err(ReadError(
            "encrypted PDF with too many object streams".into(),
        ));
    }
    let _guard = LoadGuard;
    LOAD.with(|cell| {
        *cell.borrow_mut() = Some(LoadState {
            deadline,
            used: 0,
            members: 0,
            objects: 0,
            stopped: false,
            truncated: false,
            unpacked: Vec::new(),
        });
    });
    let mut document = load_with(bytes, false)?;
    if document.get_pages().is_empty() && !load_stopped() {
        // Damaged cross-reference data: lopdf rebuilds the table by scanning the file only for
        // an unfiltered load, so ask for it explicitly.
        LOAD.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                state.unpacked.clear();
                state.objects = 0;
            }
        });
        if let Ok(rebuilt) = load_with(bytes, true)
            && !rebuilt.get_pages().is_empty()
        {
            document = rebuilt;
        }
    }
    let state = LOAD
        .with(|cell| cell.borrow_mut().take())
        .ok_or_else(|| ReadError("PDF load state lost".into()))?;
    Ok(Loaded {
        document,
        used: state.used,
        truncated: state.truncated || state.stopped,
    })
}

fn load_stopped() -> bool {
    LOAD.with(|cell| cell.borrow().as_ref().is_some_and(|s| s.stopped))
}

/// One load pass; the objects unpacked from object streams are added to the document (an
/// object already loaded is never replaced, as lopdf does).
fn load_with(bytes: &[u8], force_reconstruct: bool) -> Result<Document, ReadError> {
    let options = LoadOptions {
        password: Some(String::new()),
        filter: Some(load_filter),
        max_decompressed_size: Some(MAX_STREAM_BYTES),
        force_reconstruct,
        ..LoadOptions::default()
    };
    let mut document = Document::load_mem_with_options(bytes, options)?;
    let unpacked = LOAD.with(|cell| {
        cell.borrow_mut()
            .as_mut()
            .map(|s| std::mem::take(&mut s.unpacked))
            .unwrap_or_default()
    });
    for (id, object) in unpacked {
        document.objects.entry(id).or_insert(object);
    }
    Ok(document)
}

/// lopdf load filter, called with each top-level object. Object streams are unpacked here under
/// the document budget and dropped, so that lopdf never decodes them. The value returned for a
/// top-level object is ignored by lopdf (it keeps the object, possibly modified in place, unless
/// the filter returns `None`): `Null` avoids a copy.
fn load_filter(id: ObjectId, object: &mut Object) -> Option<(ObjectId, Object)> {
    LOAD.with(|cell| {
        let Ok(mut slot) = cell.try_borrow_mut() else {
            return Some((id, Object::Null));
        };
        let Some(state) = slot.as_mut() else {
            return Some((id, Object::Null));
        };
        if state.stopped {
            return None;
        }
        state.objects += 1;
        if state.objects > MAX_OBJECTS
            || (state.objects.is_multiple_of(OBJECTS_PER_CLOCK_CHECK)
                && Instant::now() >= state.deadline)
        {
            log::debug!("PDF load stopped by the object count or the time budget");
            state.stopped = true;
            return None;
        }
        if let Object::Stream(stream) = object
            && stream.dict.has_type(b"ObjStm")
        {
            state.unpack(stream);
            return None;
        }
        Some((id, Object::Null))
    })
}

impl LoadState {
    /// Unpacks an object stream into `unpacked`, each member parsed on its own slice.
    fn unpack(&mut self, stream: &Stream) {
        let room = OBJECT_STREAM_BUDGET.saturating_sub(self.used);
        let content = match stream.decompressed_content_with_limit(room) {
            Ok(content) => content,
            Err(e) => {
                if is_limit(&e) {
                    self.truncated = true;
                }
                log::debug!("PDF object stream not read: {e}");
                return;
            }
        };
        self.used += content.len();
        let Some(first) = stream
            .dict
            .get(b"First")
            .and_then(Object::as_i64)
            .ok()
            .and_then(|f| usize::try_from(f).ok())
            .filter(|f| *f <= content.len())
        else {
            return;
        };
        let numbers: Vec<usize> = content
            .get(..first)
            .unwrap_or_default()
            .split(|b| b.is_ascii_whitespace())
            .filter(|t| !t.is_empty())
            .map_while(|t| std::str::from_utf8(t).ok()?.parse::<usize>().ok())
            .collect();
        let mut entries: Vec<(usize, u32)> = numbers
            .as_chunks::<2>()
            .0
            .iter()
            .filter_map(|[number, offset]| Some((*offset, u32::try_from(*number).ok()?)))
            .collect();
        // Disjoint slices: sorted by offset, one member per offset.
        entries.sort_unstable();
        entries.dedup_by_key(|(offset, _)| *offset);
        for (i, (offset, number)) in entries.iter().enumerate() {
            if self.members >= MAX_OBJECT_STREAM_MEMBERS {
                self.truncated = true;
                return;
            }
            if self.members.is_multiple_of(OBJECTS_PER_CLOCK_CHECK)
                && Instant::now() >= self.deadline
            {
                self.stopped = true;
                return;
            }
            let start = first.saturating_add(*offset);
            let end = entries
                .get(i + 1)
                .map_or(content.len(), |(next, _)| first.saturating_add(*next))
                .min(content.len());
            let Some(body) = content.get(start..end) else {
                continue;
            };
            self.members += 1;
            if let Some(member) = parse_member(*number, body) {
                self.unpacked.push(((*number, 0), member));
            }
        }
    }
}

/// Parses one object of an object stream from its own bytes, through lopdf's object stream
/// parser on a one-member stream.
fn parse_member(number: u32, body: &[u8]) -> Option<Object> {
    let header = format!("{number} 0 ");
    let mut content = Vec::with_capacity(header.len() + body.len());
    content.extend_from_slice(header.as_bytes());
    content.extend_from_slice(body);
    let mut dict = Dictionary::new();
    dict.set("Type", Object::Name(b"ObjStm".to_vec()));
    dict.set("N", 1);
    dict.set("First", i64::try_from(header.len()).ok()?);
    let stream = Stream::new(dict, content);
    let mut parsed = ObjectStream::new_with_limit(&stream, None).ok()?;
    parsed.objects.remove(&(number, 0))
}
