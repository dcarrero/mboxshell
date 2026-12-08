//! Core mail entry and body types.

use chrono::{DateTime, FixedOffset, Utc};

use super::address::EmailAddress;
use super::attachment::AttachmentMeta;

/// Compact metadata for a single email message, stored in the binary index.
///
/// All indexed messages are kept in memory as `Vec<MailEntry>`.
/// Measured on a 400 000-message mailbox: about 1.3 KB of RAM per entry
/// (the struct itself plus its strings), so 1 million messages ≈ 1.3 GB.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MailEntry {
    /// Byte offset of the message start inside the MBOX file
    /// (points to the `From ` separator line).
    pub offset: u64,

    /// Total byte length of the message (from `From ` to next separator or EOF).
    pub length: u64,

    /// Parsed date from the `Date:` header.
    /// Falls back to the `From ` separator date, then to Unix epoch.
    pub date: DateTime<Utc>,

    /// Offset of the original `Date:` header, in seconds east of UTC
    /// (`+0100` → 3600). `date` stays in UTC so sorting and date searches
    /// compare instants; views and exports use [`MailEntry::local_date`].
    pub tz_offset: i32,

    /// Sender (first `From:` header).
    pub from: EmailAddress,

    /// Primary recipients (`To:`), truncated to the first 5.
    pub to: Vec<EmailAddress>,

    /// Carbon-copy recipients (`CC:`), truncated to the first 5.
    pub cc: Vec<EmailAddress>,

    /// Decoded subject line (RFC 2047 encoded-words resolved).
    pub subject: String,

    /// The `Message-ID` header value.
    pub message_id: String,

    /// The `In-Reply-To` header value, if present.
    pub in_reply_to: Option<String>,

    /// Message-IDs from the `References` header.
    pub references: Vec<String>,

    /// Whether the message contains attachments
    /// (detected via `Content-Type: multipart/mixed` or similar).
    pub has_attachments: bool,

    /// Top-level `Content-Type` of the message.
    pub content_type: String,

    /// Estimated plain-text body size in bytes.
    pub text_size: u64,

    /// Gmail labels from the `X-Gmail-Labels` header.
    ///
    /// Google Groups mailboxes have no such header; for those, the group name
    /// (`X-Google-Groups` / `X-BeenThere`) is added here as a virtual label so
    /// the sidebar works for a whole Takeout archive, not just its Gmail half.
    pub labels: Vec<String>,

    /// Explicit conversation id when the mailbox provides one (`X-GM-THRID`,
    /// written by Gmail and Google Groups exports).
    ///
    /// Threading prefers it over the reconstructed JWZ chain: it is the id the
    /// server itself assigned, so it groups a conversation correctly even when
    /// `References`/`In-Reply-To` are missing or mangled.
    pub thread_id: Option<String>,

    /// Sequential index within the MBOX (0, 1, 2, …).
    pub sequence: u64,
}

impl MailEntry {
    /// The date as written in the `Date:` header: the same instant as
    /// [`MailEntry::date`], in the sender's offset.
    ///
    /// Falls back to UTC when the stored offset is out of range.
    pub fn local_date(&self) -> DateTime<FixedOffset> {
        match FixedOffset::east_opt(self.tz_offset) {
            Some(offset) => self.date.with_timezone(&offset),
            None => self.date.fixed_offset(),
        }
    }
}

/// Full body of a message, loaded on demand.
///
/// This is **not** stored in the index — it is decoded fresh each time
/// (with an LRU cache in `MboxStore` to avoid redundant work).
#[derive(Debug, Clone)]
pub struct MailBody {
    /// Plain-text body (from `text/plain` part, or stripped from HTML).
    pub text: Option<String>,

    /// HTML body (from `text/html` part, if present).
    pub html: Option<String>,

    /// Raw headers as a single string.
    pub raw_headers: String,

    /// Attachment metadata list.
    pub attachments: Vec<AttachmentMeta>,
}
