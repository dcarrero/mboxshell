//! MIME message parsing: body extraction, attachment listing, HTML-to-text conversion.

use mail_parser::MessageParser;

use crate::error::{MboxError, Result};
use crate::model::attachment::AttachmentMeta;
use crate::model::mail::MailBody;

/// Parse a complete raw message (headers + body) and extract its content.
///
/// Uses `mail-parser` internally, with extra fallbacks for malformed messages.
pub fn parse_message_body(raw_message: &[u8]) -> Result<MailBody> {
    // Strip the leading "From " separator line if present
    let message_bytes = skip_from_line(raw_message);

    let parser = MessageParser::default();
    let parsed = parser.parse(message_bytes);

    match parsed {
        Some(msg) => {
            let raw_headers = extract_raw_headers(message_bytes);

            let text = msg
                .body_text(0)
                .map(|s| s.into_owned())
                .or_else(|| msg.body_html(0).map(|html| html_to_text(&html, 80)));

            let html = msg.body_html(0).map(|s| s.into_owned());

            let attachments = list_attachments_from_parsed(&msg);

            Ok(MailBody {
                text,
                html,
                raw_headers,
                attachments,
            })
        }
        None => {
            // Fallback: return what we can
            let raw_headers = extract_raw_headers(message_bytes);
            let body_text = extract_body_fallback(message_bytes);
            Ok(MailBody {
                text: Some(body_text),
                html: None,
                raw_headers,
                attachments: Vec::new(),
            })
        }
    }
}

/// List attachment metadata from a raw message WITHOUT decoding their content.
pub fn list_attachments(raw_message: &[u8]) -> Result<Vec<AttachmentMeta>> {
    let message_bytes = skip_from_line(raw_message);
    let parser = MessageParser::default();
    match parser.parse(message_bytes) {
        Some(msg) => Ok(list_attachments_from_parsed(&msg)),
        None => Ok(Vec::new()),
    }
}

/// Decode and extract the binary content of a specific attachment.
pub fn extract_attachment(raw_message: &[u8], attachment: &AttachmentMeta) -> Result<Vec<u8>> {
    let message_bytes = skip_from_line(raw_message);
    let parser = MessageParser::default();
    let msg = parser.parse(message_bytes).ok_or_else(|| {
        MboxError::MimeError("Failed to parse message for attachment extraction".into())
    })?;

    // Select the exact part by its position at parse time. Matching by
    // filename is unreliable: parts can share a name (all inline `image.png`)
    // or have none, which would return the wrong bytes or nothing.
    if let Some(part) = msg.attachments().nth(attachment.part_index) {
        return Ok(part.contents().to_vec());
    }

    Err(MboxError::MimeError(format!(
        "Attachment '{}' (part {}) not found in message",
        attachment.filename, attachment.part_index
    )))
}

/// Decode several attachments of one message with a single parse.
///
/// The result follows the order of `attachments`; a part that is no longer
/// where its `part_index` says comes back as `None`.
pub fn extract_attachments(
    raw_message: &[u8],
    attachments: &[&AttachmentMeta],
) -> Result<Vec<Option<Vec<u8>>>> {
    let message_bytes = skip_from_line(raw_message);
    let parser = MessageParser::default();
    let msg = parser.parse(message_bytes).ok_or_else(|| {
        MboxError::MimeError("Failed to parse message for attachment extraction".into())
    })?;
    let parts: Vec<_> = msg.attachments().collect();
    Ok(attachments
        .iter()
        .map(|a| parts.get(a.part_index).map(|p| p.contents().to_vec()))
        .collect())
}

/// Hand each attachment's decoded bytes to `visit`, by `part_index`, with a
/// single parse of the message and without copying them.
///
/// Extracting one attachment at a time parsed — and decoded every part of —
/// the whole message once per attachment: a mail with 40 files was decoded
/// 41 times.
pub fn visit_attachments(raw_message: &[u8], mut visit: impl FnMut(usize, &[u8])) -> Result<()> {
    let message_bytes = skip_from_line(raw_message);
    let parser = MessageParser::default();
    let msg = parser.parse(message_bytes).ok_or_else(|| {
        MboxError::MimeError("Failed to parse message for attachment extraction".into())
    })?;
    for (idx, part) in msg.attachments().enumerate() {
        visit(idx, part.contents());
    }
    Ok(())
}

/// Like [`visit_attachments`], also giving each attachment's file name (the
/// one [`list_attachments`] reports), so a caller that only wants the files
/// needs no separate listing pass. A message that cannot be parsed has no
/// attachments. Returns how many were visited.
pub fn visit_named_attachments(
    raw_message: &[u8],
    mut visit: impl FnMut(usize, &str, &[u8]),
) -> usize {
    use mail_parser::MimeHeaders;

    let message_bytes = skip_from_line(raw_message);
    let Some(msg) = MessageParser::default().parse(message_bytes) else {
        return 0;
    };
    let mut count = 0;
    for (idx, part) in msg.attachments().enumerate() {
        match part.attachment_name() {
            Some(name) => visit(idx, name, part.contents()),
            None => visit(idx, &format!("attachment_{idx}"), part.contents()),
        }
        count += 1;
    }
    count
}

/// Build attachment metadata from a parsed `mail_parser::Message`.
fn list_attachments_from_parsed(msg: &mail_parser::Message<'_>) -> Vec<AttachmentMeta> {
    use mail_parser::MimeHeaders;

    let mut result = Vec::new();

    for (idx, part) in msg.attachments().enumerate() {
        let filename = part
            .attachment_name()
            .map(String::from)
            .unwrap_or_else(|| format!("attachment_{idx}"));

        let content_type = part
            .content_type()
            .map(|ct: &mail_parser::ContentType| {
                let main = ct.ctype();
                match ct.subtype() {
                    Some(sub) => format!("{main}/{sub}"),
                    None => main.to_string(),
                }
            })
            .unwrap_or_else(|| "application/octet-stream".to_string());

        let is_inline = part
            .content_disposition()
            .map(|d: &mail_parser::ContentType| d.ctype() == "inline")
            .unwrap_or(false);

        let content_id = part.content_id().and_then(bare_content_id);

        result.push(AttachmentMeta {
            filename,
            content_type,
            size: part.contents().len() as u64,
            encoding: String::new(), // mail-parser already decoded it
            content_id,
            is_inline,
            content_offset: 0,
            content_length: part.contents().len() as u64,
            part_index: idx,
        });
    }

    result
}

/// A `Content-ID` as HTML references it after `cid:`: no angle brackets, no
/// surrounding whitespace, no control characters. `None` when nothing is left.
fn bare_content_id(raw: &str) -> Option<String> {
    let id: String = raw
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    (!id.is_empty()).then_some(id)
}

/// Skip the `From ` separator line at the start of MBOX messages.
fn skip_from_line(data: &[u8]) -> &[u8] {
    // Handle BOM
    let data = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &data[3..]
    } else {
        data
    };

    if data.starts_with(b"From ") {
        // Find end of line
        if let Some(pos) = data.iter().position(|&b| b == b'\n') {
            return &data[pos + 1..];
        }
    }
    data
}

/// Find the header/body boundary: the earliest of an LF blank line (`\n\n`) and
/// a CRLF blank line (`\r\n\r\n`). Returns the byte offset of the blank line and
/// the separator length. Taking the earliest avoids mis-detecting the boundary
/// on a message with CRLF headers but an LF-only blank line early in the body.
fn header_body_split(text: &str) -> Option<(usize, usize)> {
    match (text.find("\n\n"), text.find("\r\n\r\n")) {
        (Some(lf), Some(crlf)) => {
            if lf <= crlf {
                Some((lf, 2))
            } else {
                Some((crlf, 4))
            }
        }
        (Some(lf), None) => Some((lf, 2)),
        (None, Some(crlf)) => Some((crlf, 4)),
        (None, None) => None,
    }
}

/// Extract the raw headers as a string (everything before the first blank line).
fn extract_raw_headers(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    match header_body_split(&text) {
        Some((pos, _)) => text[..pos].to_string(),
        None => text.to_string(),
    }
}

/// Fallback body extraction when `mail-parser` cannot parse the message.
fn extract_body_fallback(data: &[u8]) -> String {
    let text = String::from_utf8_lossy(data);
    match header_body_split(&text) {
        Some((pos, sep_len)) => text[pos + sep_len..].to_string(),
        None => String::new(),
    }
}

/// Convert HTML to plain text for terminal display.
///
/// Uses the `html2text` crate for proper rendering of tables, lists,
/// headings, links and nested structures. `width` is the target line
/// width in columns; pass the actual terminal width when available, or
/// a sensible default (e.g. 100) otherwise.
pub fn html_to_text(html: &str, width: usize) -> String {
    let width = width.max(20);
    // Overflowing the width beats failing: a table nested deep enough can be
    // wider than the terminal, and html2text would then return `TooNarrow`.
    // `plain()` marks emphasis with `*`/`**` since html2text 0.13; the
    // undecorated config with link footnotes reads like the old output.
    html2text::config::plain_no_decorate()
        .link_footnotes(true)
        .allow_width_overflow()
        .string_from_read(html.as_bytes(), width)
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "html2text failed; showing the HTML source");
            html.to_string()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skip_from_line() {
        let data = b"From user@example.com Thu Jan 01 00:00:00 2024\nSubject: Test\n\nBody\n";
        let result = skip_from_line(data);
        assert!(result.starts_with(b"Subject:"));
    }

    #[test]
    fn test_skip_from_line_no_from() {
        let data = b"Subject: Test\n\nBody\n";
        let result = skip_from_line(data);
        assert_eq!(result, data);
    }

    #[test]
    fn test_html_to_text_basic() {
        let html = "<p>Hello <b>world</b></p><p>Second paragraph</p>";
        let text = html_to_text(html, 80);
        assert!(text.contains("Hello world"), "{text:?}");
        assert!(text.contains("Second paragraph"));
    }

    #[test]
    fn test_html_to_text_entities() {
        let html = "Tom &amp; Jerry &lt;3&gt;";
        let text = html_to_text(html, 80);
        assert_eq!(text.trim(), "Tom & Jerry <3>");
    }

    #[test]
    fn test_html_to_text_removes_scripts() {
        let html = "Before<script>alert('xss')</script>After";
        let text = html_to_text(html, 80);
        assert_eq!(text.trim(), "BeforeAfter");
    }

    #[test]
    fn test_html_to_text_tables() {
        let html = "<table><tr><th>Col1</th><th>Col2</th></tr>\
                    <tr><td>A</td><td>B</td></tr></table>";
        let text = html_to_text(html, 60);
        assert!(text.contains("Col1"));
        assert!(text.contains("Col2"));
        assert!(text.contains('A'));
        assert!(text.contains('B'));
    }

    #[test]
    fn test_html_to_text_links() {
        let html = r#"Click <a href="https://example.com">here</a>"#;
        let text = html_to_text(html, 80);
        assert!(text.contains("here"));
        assert!(text.contains("example.com"));
    }

    #[test]
    fn test_extract_raw_headers() {
        let data = b"From: alice@example.com\nSubject: Hi\n\nBody here\n";
        let headers = extract_raw_headers(data);
        assert!(headers.contains("From: alice@example.com"));
        assert!(headers.contains("Subject: Hi"));
        assert!(!headers.contains("Body here"));
    }

    #[test]
    fn test_extract_attachment_duplicate_filenames() {
        // Two attachments share the filename "data.txt" but carry different
        // bodies. Selecting by name would return the first for both; selecting
        // by part index must return the correct bytes for each.
        let raw = b"Subject: Test\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"BOUND\"\r\n\
\r\n\
--BOUND\r\n\
Content-Type: text/plain\r\n\
\r\n\
Body text\r\n\
--BOUND\r\n\
Content-Type: text/plain; name=\"data.txt\"\r\n\
Content-Disposition: attachment; filename=\"data.txt\"\r\n\
\r\n\
AAA\r\n\
--BOUND\r\n\
Content-Type: text/plain; name=\"data.txt\"\r\n\
Content-Disposition: attachment; filename=\"data.txt\"\r\n\
\r\n\
BBB\r\n\
--BOUND--\r\n";
        let metas = list_attachments(raw).unwrap();
        assert_eq!(metas.len(), 2, "expected two attachments");
        assert_eq!(metas[0].part_index, 0);
        assert_eq!(metas[1].part_index, 1);

        let first = extract_attachment(raw, &metas[0]).unwrap();
        let second = extract_attachment(raw, &metas[1]).unwrap();
        assert!(first.starts_with(b"AAA"), "part 0 must be AAA");
        assert!(
            second.starts_with(b"BBB"),
            "part 1 must be BBB, not the first same-named part"
        );
        assert_ne!(first, second);
    }

    #[test]
    fn test_extract_attachment_unnamed_part() {
        // An attachment with no filename gets a synthesized display name, but
        // its real part name is empty; positional selection must still find it.
        let raw = b"Subject: Test\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"BOUND\"\r\n\
\r\n\
--BOUND\r\n\
Content-Type: text/plain\r\n\
\r\n\
Body text\r\n\
--BOUND\r\n\
Content-Type: application/octet-stream\r\n\
Content-Disposition: attachment\r\n\
\r\n\
PAYLOAD\r\n\
--BOUND--\r\n";
        let metas = list_attachments(raw).unwrap();
        assert_eq!(metas.len(), 1);
        assert_eq!(metas[0].filename, "attachment_0");
        let data = extract_attachment(raw, &metas[0]).unwrap();
        assert!(data.starts_with(b"PAYLOAD"));
    }

    #[test]
    fn test_header_body_split_prefers_earliest_boundary() {
        // CRLF headers with the real `\r\n\r\n` boundary, then an LF-only blank
        // line inside the body. The header slice must stop at the CRLF boundary,
        // not leak the body up to the later `\n\n`.
        let data = b"Subject: Hi\r\nFrom: a@b\r\n\r\nbody line 1\n\nbody line 2\n";
        let headers = extract_raw_headers(data);
        assert!(headers.contains("Subject: Hi"));
        assert!(headers.contains("From: a@b"));
        assert!(
            !headers.contains("body line 1"),
            "body must not leak into headers, got: {headers:?}"
        );
        let body = extract_body_fallback(data);
        assert!(body.starts_with("body line 1"), "body was: {body:?}");
    }

    #[test]
    fn test_inline_image_carries_content_id() {
        let raw = b"From a@x Thu Jan 01 00:00:00 2024\n\
MIME-Version: 1.0\n\
Content-Type: multipart/related; boundary=\"b\"\n\
\n\
--b\n\
Content-Type: text/html; charset=utf-8\n\
\n\
<img src=\"cid:logo123@example.com\">\n\
--b\n\
Content-Type: image/png; name=\"logo.png\"\n\
Content-Disposition: inline; filename=\"logo.png\"\n\
Content-ID: <logo123@example.com>\n\
Content-Transfer-Encoding: base64\n\
\n\
iVBORw0KGgo=\n\
--b\n\
Content-Type: application/pdf; name=\"doc.pdf\"\n\
Content-Disposition: attachment; filename=\"doc.pdf\"\n\
Content-Transfer-Encoding: base64\n\
\n\
JVBERi0=\n\
--b--\n";
        let atts = list_attachments(raw).unwrap();
        assert_eq!(atts.len(), 2);
        let logo = atts.iter().find(|a| a.filename == "logo.png").unwrap();
        assert_eq!(logo.content_id.as_deref(), Some("logo123@example.com"));
        assert!(logo.is_inline);
        let pdf = atts.iter().find(|a| a.filename == "doc.pdf").unwrap();
        assert_eq!(pdf.content_id, None);
        // The body path fills it too (it is what the exporters use).
        let body = parse_message_body(raw).unwrap();
        assert!(body
            .attachments
            .iter()
            .any(|a| a.content_id.as_deref() == Some("logo123@example.com")));
    }

    #[test]
    fn test_bare_content_id() {
        assert_eq!(bare_content_id(" <a@b> ").as_deref(), Some("a@b"));
        assert_eq!(bare_content_id("a@b").as_deref(), Some("a@b"));
        assert_eq!(bare_content_id("<a\r\n@b>").as_deref(), Some("a@b"));
        assert_eq!(bare_content_id("<>"), None);
    }
}
