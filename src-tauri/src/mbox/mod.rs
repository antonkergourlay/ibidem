//! Reading mbox files: splitting into raw messages and MIME parsing.

mod envelope;
pub mod extract;
pub mod message;
#[cfg(test)]
mod perf_tests;
pub mod splitter;

pub use envelope::envelope_date;
pub use message::{
    Address, Attachment, Header, ParsedMessage, attachment_bytes, attachments_bytes, is_expunged,
    list_attachments, parse_message, parse_message_for_index, unescape_mboxrd,
};
pub use message::{AttachmentContent, attachment_contents};
pub use splitter::{
    MAX_MESSAGE_BYTES, MboxSplitter, RawMessage, read_message_at, split_mbox_bytes,
};
