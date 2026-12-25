//! Tantivy schema (spec §4) and field handles.
//!
//! Implementation deviation from the spec table: tantivy indexes and stores the same value,
//! but `from/to/cc/bcc` must be indexed as "name <address>" while stored as JSON, and `body`
//! is indexed in full but stored truncated. We therefore use companion stored fields
//! (`*_json`, `body_stored`). The indexed field names are the ones from the spec.

use tantivy::schema::{
    FAST, FacetOptions, Field, INDEXED, IndexRecordOption, STORED, STRING, Schema,
    TextFieldIndexing, TextOptions,
};

use super::tokenizers::{EMAIL_TOKENIZER, FILENAME_TOKENIZER, LABEL_TOKENIZER, TEXT_TOKENIZER};
use crate::error::{AppError, Result};

/// Index format version (schema, tokenizers, field contents). Any change increments it: an
/// index with another format is rebuilt when reopened (`mailbox-meta.json` → `index_format`).
///
/// - 1: v0.1 (implicit: `mailbox-meta.json` without `index_format`);
/// - 2: `message_key` field (annotation layer);
/// - 3: Thunderbird deleted messages (`X-Mozilla-Status` & 0x0008) not indexed; a message
///   larger than `mbox::MAX_MESSAGE_BYTES` indexed on its beginning, with its real size;
/// - 4: `message_key` of a message without Message-ID = content fingerprint (`h:`) instead of
///   its position (`seq:`), which changed when the file was modified (ANN-R1);
/// - 5 (v0.6): `attachment_text` (text extracted from the attachments, `attachment:` operator)
///   with its stored prefix `attachment_text_stored`, and `from_domain` (sender domains).
pub const INDEX_FORMAT_VERSION: u32 = 5;

pub const F_ID: &str = "id";
pub const F_OFFSET: &str = "offset";
pub const F_LENGTH: &str = "length";
pub const F_MESSAGE_ID: &str = "message_id";
/// Annotation key of the message (`annotations::message_key`): indexed as is (raw) and as a
/// fast field, to resolve key → id and id → key without loading the stored documents.
pub const F_MESSAGE_KEY: &str = "message_key";
pub const F_THREAD_ID: &str = "thread_id";
pub const F_DATE: &str = "date";
pub const F_FROM: &str = "from";
pub const F_TO: &str = "to";
pub const F_CC: &str = "cc";
pub const F_BCC: &str = "bcc";
pub const F_FROM_JSON: &str = "from_json";
pub const F_TO_JSON: &str = "to_json";
pub const F_CC_JSON: &str = "cc_json";
pub const F_BCC_JSON: &str = "bcc_json";
pub const F_FROM_ADDR: &str = "from_addr";
/// Domain of each sender address (lowercase, after the last `@`), raw and fast (statistics).
pub const F_FROM_DOMAIN: &str = "from_domain";
pub const F_SUBJECT: &str = "subject";
pub const F_BODY: &str = "body";
pub const F_BODY_STORED: &str = "body_stored";
pub const F_ATTACHMENT_NAMES: &str = "attachment_names";
/// Text extracted from the attachments (`mbox::extract`), indexed in full, not stored.
pub const F_ATTACHMENT_TEXT: &str = "attachment_text";
/// First 64 KiB of `attachment_text`, stored for snippets.
pub const F_ATTACHMENT_TEXT_STORED: &str = "attachment_text_stored";
pub const F_HAS_ATTACHMENT: &str = "has_attachment";
pub const F_ATTACHMENT_COUNT: &str = "attachment_count";
pub const F_SIZE: &str = "size";
pub const F_LABELS: &str = "labels";
pub const F_LABEL_FACET: &str = "label_facet";
pub const F_PREVIEW: &str = "preview";

/// Handles of every field of the schema.
#[derive(Debug, Clone, Copy)]
pub struct Fields {
    pub id: Field,
    pub offset: Field,
    pub length: Field,
    pub message_id: Field,
    pub message_key: Field,
    pub thread_id: Field,
    pub date: Field,
    pub from: Field,
    pub to: Field,
    pub cc: Field,
    pub bcc: Field,
    pub from_json: Field,
    pub to_json: Field,
    pub cc_json: Field,
    pub bcc_json: Field,
    pub from_addr: Field,
    pub from_domain: Field,
    pub subject: Field,
    pub body: Field,
    pub body_stored: Field,
    pub attachment_names: Field,
    pub attachment_text: Field,
    pub attachment_text_stored: Field,
    pub has_attachment: Field,
    pub attachment_count: Field,
    pub size: Field,
    pub labels: Field,
    pub label_facet: Field,
    pub preview: Field,
}

fn text_options(tokenizer: &str, stored: bool) -> TextOptions {
    let indexing = TextFieldIndexing::default()
        .set_tokenizer(tokenizer)
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let options = TextOptions::default().set_indexing_options(indexing);
    if stored {
        options.set_stored()
    } else {
        options
    }
}

/// Builds the index schema.
pub fn build_schema() -> Schema {
    let mut b = Schema::builder();
    b.add_u64_field(F_ID, INDEXED | STORED | FAST);
    b.add_u64_field(F_OFFSET, STORED);
    b.add_u64_field(F_LENGTH, STORED);
    b.add_text_field(F_MESSAGE_ID, STRING | STORED);
    b.add_text_field(F_MESSAGE_KEY, STRING | FAST);
    b.add_text_field(F_THREAD_ID, STRING | STORED);
    b.add_i64_field(F_DATE, INDEXED | STORED | FAST);
    b.add_text_field(F_FROM, text_options(EMAIL_TOKENIZER, false));
    b.add_text_field(F_TO, text_options(EMAIL_TOKENIZER, false));
    b.add_text_field(F_CC, text_options(EMAIL_TOKENIZER, false));
    b.add_text_field(F_BCC, text_options(EMAIL_TOKENIZER, false));
    b.add_text_field(F_FROM_JSON, STORED);
    b.add_text_field(F_TO_JSON, STORED);
    b.add_text_field(F_CC_JSON, STORED);
    b.add_text_field(F_BCC_JSON, STORED);
    b.add_text_field(F_FROM_ADDR, STRING | FAST);
    b.add_text_field(F_FROM_DOMAIN, STRING | FAST);
    b.add_text_field(F_SUBJECT, text_options(TEXT_TOKENIZER, true));
    b.add_text_field(F_BODY, text_options(TEXT_TOKENIZER, false));
    b.add_text_field(F_BODY_STORED, STORED);
    b.add_text_field(F_ATTACHMENT_NAMES, text_options(FILENAME_TOKENIZER, true));
    b.add_text_field(F_ATTACHMENT_TEXT, text_options(TEXT_TOKENIZER, false));
    b.add_text_field(F_ATTACHMENT_TEXT_STORED, STORED);
    b.add_u64_field(F_HAS_ATTACHMENT, INDEXED | FAST);
    b.add_u64_field(F_ATTACHMENT_COUNT, STORED | FAST);
    b.add_u64_field(F_SIZE, INDEXED | STORED | FAST);
    b.add_text_field(F_LABELS, text_options(LABEL_TOKENIZER, true));
    b.add_facet_field(F_LABEL_FACET, FacetOptions::default());
    b.add_text_field(F_PREVIEW, STORED);
    b.build()
}

fn field(schema: &Schema, name: &str) -> Result<Field> {
    schema
        .get_field(name)
        .map_err(|_| AppError::Index(format!("incompatible index schema: field `{name}` missing")))
}

impl Fields {
    /// Resolves the fields in `schema`; fails if the index has an incompatible schema.
    pub fn from_schema(schema: &Schema) -> Result<Fields> {
        Ok(Fields {
            id: field(schema, F_ID)?,
            offset: field(schema, F_OFFSET)?,
            length: field(schema, F_LENGTH)?,
            message_id: field(schema, F_MESSAGE_ID)?,
            message_key: field(schema, F_MESSAGE_KEY)?,
            thread_id: field(schema, F_THREAD_ID)?,
            date: field(schema, F_DATE)?,
            from: field(schema, F_FROM)?,
            to: field(schema, F_TO)?,
            cc: field(schema, F_CC)?,
            bcc: field(schema, F_BCC)?,
            from_json: field(schema, F_FROM_JSON)?,
            to_json: field(schema, F_TO_JSON)?,
            cc_json: field(schema, F_CC_JSON)?,
            bcc_json: field(schema, F_BCC_JSON)?,
            from_addr: field(schema, F_FROM_ADDR)?,
            from_domain: field(schema, F_FROM_DOMAIN)?,
            subject: field(schema, F_SUBJECT)?,
            body: field(schema, F_BODY)?,
            body_stored: field(schema, F_BODY_STORED)?,
            attachment_names: field(schema, F_ATTACHMENT_NAMES)?,
            attachment_text: field(schema, F_ATTACHMENT_TEXT)?,
            attachment_text_stored: field(schema, F_ATTACHMENT_TEXT_STORED)?,
            has_attachment: field(schema, F_HAS_ATTACHMENT)?,
            attachment_count: field(schema, F_ATTACHMENT_COUNT)?,
            size: field(schema, F_SIZE)?,
            labels: field(schema, F_LABELS)?,
            label_facet: field(schema, F_LABEL_FACET)?,
            preview: field(schema, F_PREVIEW)?,
        })
    }
}
