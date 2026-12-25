//! Time and memory bounds of the PDF text extraction on hostile files (a test binary of its own,
//! so that its counting allocator measures only these extractions). The files are small and
//! decompress to hundreds of MiB when read naively.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lopdf::{Dictionary, Document, Object, SaveOptions, Stream};
use mbox_viewer_lib::mbox::extract::attachment_text;

struct Counting;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let now = CURRENT.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
            PEAK.fetch_max(now, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        CURRENT.fetch_sub(layout.size(), Ordering::Relaxed);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The tests run one at a time so that the peak of one is not mixed with another.
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

const MIB: usize = 1024 * 1024;
/// Peak memory allowed above the input for one extraction.
const MAX_PEAK: usize = 200 * MIB;
/// Wall-clock time allowed for one extraction (the safety net is 10 s; these files must stop
/// long before, on the decompression budget).
const MAX_TIME: Duration = Duration::from_secs(5);

/// Runs the extraction, returns (text, truncated, elapsed, peak bytes above the start).
fn measure(bytes: &[u8]) -> (String, bool, Duration, usize) {
    let base = CURRENT.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let started = Instant::now();
    let out = attachment_text(bytes, "application/pdf", Some("x.pdf")).expect("a PDF result");
    let elapsed = started.elapsed();
    let peak = PEAK.load(Ordering::Relaxed).saturating_sub(base);
    (out.text, out.truncated, elapsed, peak)
}

fn compressed(dict: Dictionary, content: Vec<u8>) -> Object {
    let mut stream = Stream::new(dict, content);
    stream.compress().expect("compress");
    Object::Stream(stream)
}

fn helvetica() -> Object {
    let mut font = Dictionary::new();
    font.set("Type", Object::Name(b"Font".to_vec()));
    font.set("Subtype", Object::Name(b"Type1".to_vec()));
    font.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
    Object::Dictionary(font)
}

/// `pages` pages sharing one content stream `content`.
fn shared_content_pdf(content: Vec<u8>, pages: usize, object_streams: bool) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(helvetica());
    let content_id = doc.add_object(compressed(Dictionary::new(), content));
    let mut kids = Vec::new();
    for _ in 0..pages {
        let mut resources = Dictionary::new();
        let mut fonts = Dictionary::new();
        fonts.set("F1", Object::Reference(font_id));
        resources.set("Font", Object::Dictionary(fonts));
        let mut page = Dictionary::new();
        page.set("Type", Object::Name(b"Page".to_vec()));
        page.set("Parent", Object::Reference(pages_id));
        page.set("Contents", Object::Reference(content_id));
        page.set("Resources", Object::Dictionary(resources));
        kids.push(Object::Reference(doc.add_object(Object::Dictionary(page))));
    }
    let mut tree = Dictionary::new();
    tree.set("Type", Object::Name(b"Pages".to_vec()));
    tree.set("Count", i64::try_from(pages).expect("count"));
    tree.set("Kids", Object::Array(kids));
    doc.objects.insert(pages_id, Object::Dictionary(tree));
    let mut catalog = Dictionary::new();
    catalog.set("Type", Object::Name(b"Catalog".to_vec()));
    catalog.set("Pages", Object::Reference(pages_id));
    let catalog_id = doc.add_object(Object::Dictionary(catalog));
    doc.trailer.set("Root", Object::Reference(catalog_id));
    let mut out = Vec::new();
    if object_streams {
        let options = SaveOptions::builder()
            .use_object_streams(true)
            .use_xref_streams(true)
            .build();
        doc.save_with_options(&mut out, options).expect("save");
    } else {
        doc.save_to(&mut out).expect("save");
    }
    out
}

#[test]
fn shared_operator_flood_is_read_once_and_bounded() {
    let _serial = serial();
    // 31 MiB of `q ` operators shared by 2000 pages (about 350 KB on disk).
    let bytes = shared_content_pdf(b"q ".repeat(31 * MIB / 2), 2000, false);
    assert!(bytes.len() < MIB);
    let (_, truncated, elapsed, peak) = measure(&bytes);
    assert!(truncated);
    assert!(elapsed < MAX_TIME, "{elapsed:?}");
    assert!(peak < MAX_PEAK, "peak {} MiB", peak / MIB);
}

#[test]
fn shared_text_flood_is_bounded() {
    let _serial = serial();
    let bytes = {
        let mut content = b"BT /F1 12 Tf ".to_vec();
        while content.len() < 31 * MIB {
            content.extend_from_slice(b"(A) Tj ");
        }
        content.extend_from_slice(b"ET");
        shared_content_pdf(content, 2000, false)
    };
    let (text, truncated, elapsed, peak) = measure(&bytes);
    assert!(truncated);
    assert!(text.len() <= 2 * MIB);
    assert!(elapsed < MAX_TIME, "{elapsed:?}");
    assert!(peak < MAX_PEAK, "peak {} MiB", peak / MIB);
}

#[test]
fn object_stream_flood_stops_on_the_document_budget() {
    let _serial = serial();
    // 600 object streams of 31 MiB each (decompressed), on top of a readable page.
    let mut body = b"%PDF-1.5\n".to_vec();
    let mut offsets = Vec::new();
    let mut push = |body: &mut Vec<u8>, number: usize, object: &[u8]| {
        offsets.push((number, body.len()));
        body.extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        body.extend_from_slice(object);
        body.extend_from_slice(b"\nendobj\n");
    };
    push(&mut body, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    push(&mut body, 2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    push(
        &mut body,
        3,
        b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    );
    push(
        &mut body,
        4,
        b"<< /Length 30 >>\nstream\nBT /F1 12 Tf (kept text) Tj ET\nendstream",
    );
    push(
        &mut body,
        5,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );
    let mut inner = b"1000 0 ".to_vec();
    let first = inner.len();
    inner.resize(31 * MIB, b' ');
    let mut flood = Stream::new(Dictionary::new(), inner);
    flood.compress().expect("compress");
    let compressed = flood.content;
    for k in 0..600 {
        let mut object = format!(
            "<< /Type /ObjStm /N 1 /First {first} /Filter /FlateDecode /Length {} >>\nstream\n",
            compressed.len()
        )
        .into_bytes();
        object.extend_from_slice(&compressed);
        object.extend_from_slice(b"\nendstream");
        push(&mut body, 6 + k, &object);
    }
    let xref = body.len();
    let size = 6 + 600;
    body.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for (_, offset) in &offsets {
        body.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    body.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    assert!(body.len() < 20 * MIB);
    let (text, truncated, elapsed, peak) = measure(&body);
    assert!(truncated);
    assert_eq!(text, "kept text");
    assert!(elapsed < MAX_TIME, "{elapsed:?}");
    assert!(peak < MAX_PEAK + body.len(), "peak {} MiB", peak / MIB);
}

#[test]
fn object_streams_of_an_ordinary_file_are_unpacked() {
    let _serial = serial();
    let bytes = shared_content_pdf(
        b"BT /F1 12 Tf 72 700 Td (Packed objects) Tj ET".to_vec(),
        3,
        true,
    );
    assert!(
        bytes.windows(7).any(|w| w == b"/ObjStm"),
        "the file uses object streams"
    );
    let (text, truncated, _, _) = measure(&bytes);
    // The shared content stream is read once.
    assert_eq!(text, "Packed objects");
    assert!(!truncated);
}
