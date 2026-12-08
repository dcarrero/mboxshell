//! Mail list widget — virtual-scrolling table of messages.

use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Block, Borders, Row, Table};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::i18n;
use crate::tui::app::{App, PanelFocus, SortColumn};
use crate::tui::text::sanitize_line;
use crate::tui::theme::current_theme;

/// Width of the date column for `format` (`general.date_format`, already
/// validated): its widest rendering — a Wednesday in September, two-digit
/// day and hour — plus one column of padding, between 6 and 40 columns.
fn date_column_width(format: &str) -> u16 {
    let widest = chrono::NaiveDate::from_ymd_opt(2026, 9, 30)
        .and_then(|d| d.and_hms_opt(23, 59, 59))
        .map(|dt| dt.and_utc().format(format).to_string())
        .unwrap_or_default();
    (widest.width() as u16 + 1).clamp(6, 40)
}

/// Render the message list table with virtual scrolling.
pub fn render(frame: &mut Frame, app: &mut App, area: Rect) {
    let theme = current_theme();

    let is_focused = app.focus == PanelFocus::MailList;
    let border_style = if is_focused {
        theme.border_focused
    } else {
        theme.border
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(i18n::tui_messages_title());

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    // Header row takes 1 line, rest is data
    let viewport_height = (inner.height as usize).saturating_sub(1);
    app.list_viewport_height = viewport_height;

    // Column widths
    let date_format = crate::config::active().general.date_format.as_str();
    let mark_w = 2u16;
    let date_w = date_column_width(date_format);
    let size_w = 8u16;
    let att_w = 2u16;
    let from_w = 20u16.min(inner.width / 4);
    let fixed = mark_w + date_w + from_w + size_w + att_w + 5; // 5 for padding
    let subject_w = inner.width.saturating_sub(fixed);

    let constraints = [
        Constraint::Length(mark_w),
        Constraint::Length(date_w),
        Constraint::Length(from_w),
        Constraint::Min(subject_w),
        Constraint::Length(size_w),
        Constraint::Length(att_w),
    ];

    // Sort indicator
    let sort_arrow = |col: SortColumn| -> &str {
        if app.sort_column == col {
            if app.sort_ascending {
                " ^"
            } else {
                " v"
            }
        } else {
            ""
        }
    };

    let h_date = format!("{}{}", i18n::tui_col_date(), sort_arrow(SortColumn::Date));
    let h_from = format!("{}{}", i18n::tui_col_from(), sort_arrow(SortColumn::From));
    let h_subject = format!(
        "{}{}",
        i18n::tui_col_subject(),
        sort_arrow(SortColumn::Subject)
    );
    let h_size = format!("{}{}", i18n::tui_col_size(), sort_arrow(SortColumn::Size));

    let header = Row::new(vec![
        " ".to_string(),
        h_date,
        h_from,
        h_subject,
        h_size,
        String::new(),
    ])
    .style(theme.list_header);

    // Virtual scrolling: only build rows for visible range
    // Never start past the end of the list, whatever shortened it.
    let start = app
        .list_scroll_offset
        .min(app.visible_count().saturating_sub(1));
    let end = (start + viewport_height).min(app.visible_count());

    let rows: Vec<Row> = (start..end)
        .map(|vis_idx| {
            let real_idx = app.visible_indices[vis_idx];
            let entry = &app.entries[real_idx];

            let is_selected = vis_idx == app.selected;
            let is_marked = app.marked.contains(&entry.offset);

            // `>` marks the selected row in text, not just by its colors, so
            // it survives NO_COLOR, monochrome terminals and color blindness.
            let mark = format!(
                "{}{}",
                if is_selected { ">" } else { " " },
                if is_marked { "*" } else { " " }
            );
            let date = entry.local_date().format(date_format).to_string();

            let from_display = if entry.from.display_name.is_empty() {
                entry.from.address.clone()
            } else {
                entry.from.display_name.clone()
            };
            let from_truncated = truncate_str(&sanitize_line(&from_display), from_w as usize);

            // Indent subject in threaded view
            let depth = app.thread_depth(vis_idx);
            let indent = if depth > 0 {
                // Cap visual indentation at depth 4 to preserve readability
                let capped = depth.min(4);
                let mut prefix = String::new();
                for _ in 0..capped.saturating_sub(1) {
                    prefix.push('\u{2502}'); // │
                }
                prefix.push('\u{2514}'); // └
                prefix.push(' ');
                prefix
            } else {
                String::new()
            };
            // Columns, not bytes: each box-drawing char is 3 bytes but 1 column.
            let avail_subj = (subject_w as usize).saturating_sub(indent.width());
            let subject_truncated = format!(
                "{indent}{}",
                truncate_str(&sanitize_line(&entry.subject), avail_subj)
            );

            let size = humansize::format_size(entry.length, humansize::BINARY);
            let att = if entry.has_attachments { "@" } else { " " };

            let style = if is_selected {
                theme.list_selected
            } else if is_marked {
                theme.list_marked
            } else {
                theme.list_normal
            };

            Row::new(vec![
                mark,
                date,
                from_truncated,
                subject_truncated,
                size,
                att.to_string(),
            ])
            .style(style)
        })
        .collect();

    let table = Table::new(rows, constraints)
        .header(header)
        .column_spacing(1);

    frame.render_widget(table, inner);

    // Park the terminal's real cursor on the selected row. Screen readers,
    // braille displays and screen magnifiers follow the cursor, not colors;
    // an input field or popup drawn later moves it to where typing happens.
    if is_focused && app.selected >= start && app.selected < end {
        let row = (app.selected - start) as u16;
        frame.set_cursor_position((inner.x, inner.y + 1 + row));
    }
}

/// Truncate a string to fit within `max_width` columns, adding "..." if needed.
fn truncate_str(s: &str, max_width: usize) -> String {
    let width = UnicodeWidthStr::width(s);
    if width <= max_width {
        s.to_string()
    } else if max_width <= 3 {
        s.chars().take(max_width).collect()
    } else {
        let mut result = String::new();
        let mut current_width = 0;
        for ch in s.chars() {
            let ch_width = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            if current_width + ch_width + 3 > max_width {
                break;
            }
            result.push(ch);
            current_width += ch_width;
        }
        result.push_str("...");
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_column_width_follows_format() {
        // The default "%Y-%m-%d %H:%M" is 16 columns, plus padding.
        assert_eq!(date_column_width("%Y-%m-%d %H:%M"), 17);
        assert_eq!(date_column_width("%d/%m/%y"), 9);
        // "Wednesday 30 September 2026" is the widest English rendering.
        assert_eq!(date_column_width("%A %d %B %Y"), 28);
        assert_eq!(date_column_width("%d"), 6);
    }
}
