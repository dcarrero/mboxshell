//! JWZ-based email threading algorithm.
//!
//! Groups messages into conversation threads using `Message-ID`,
//! `In-Reply-To`, and `References` headers.
//!
//! Reference: <https://www.jwz.org/doc/threading.html>

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use crate::model::mail::MailEntry;

/// A complete thread of related messages.
#[derive(Debug)]
pub struct Thread {
    /// `Message-ID` of the root message (or a synthetic ID for orphan roots).
    pub root_message_id: String,
    /// Normalized subject of the thread.
    pub subject: String,
    /// Total number of messages in the thread.
    pub total_count: usize,
    /// Date range: (oldest, newest).
    pub date_range: (DateTime<Utc>, DateTime<Utc>),
    /// Flattened list of `(entry_index, depth)` pairs, pre-ordered.
    pub nodes: Vec<(usize, usize)>,
}

/// Internal container used during the threading algorithm.
#[derive(Debug)]
struct Container {
    /// Index into the `entries` slice, if this container has an actual message.
    entry_index: Option<usize>,
    /// `Message-ID` for this container.
    message_id: String,
    /// Parent container `Message-ID`, if known.
    parent: Option<String>,
    /// Children container `Message-ID`s.
    children: Vec<String>,
}

/// Build threads from a slice of mail entries.
///
/// Returns threads sorted by the newest message date (descending).
pub fn build_threads(entries: &[MailEntry]) -> Vec<Thread> {
    if entries.is_empty() {
        return Vec::new();
    }

    // Step 1: Build a container for every known Message-ID.
    let mut containers: HashMap<String, Container> = HashMap::new();

    for (idx, entry) in entries.iter().enumerate() {
        let mid = normalize_id(&entry.message_id);
        if mid.is_empty() {
            // Synthesize an ID for messages without one. It starts with NUL,
            // which `normalize_id` strips from every real id, so no
            // Message-ID a sender writes can ever claim this container.
            let synth = format!("\u{0}synth\u{0}{idx}");
            containers.insert(
                synth.clone(),
                Container {
                    entry_index: Some(idx),
                    message_id: synth,
                    parent: None,
                    children: Vec::new(),
                },
            );
            continue;
        }

        // A repeated Message-ID would take over the container of the message
        // that claimed it first, whose index is then referenced by nothing and
        // silently vanishes from the threaded view. Give the later copy an id of
        // its own; it still links to the conversation through its references.
        let mid = if containers
            .get(&mid)
            .is_some_and(|c: &Container| c.entry_index.is_some())
        {
            // NUL-prefixed for the same reason as the synthetic ids above.
            format!("\u{0}dup\u{0}{idx}")
        } else {
            mid
        };

        // Get or create this message's container
        let c = containers.entry(mid.clone()).or_insert_with(|| Container {
            entry_index: None,
            message_id: mid.clone(),
            parent: None,
            children: Vec::new(),
        });
        c.entry_index = Some(idx);

        // Step 2: Link references chain.
        // References: A B C D means A→B→C→D→this_message
        let mut refs: Vec<String> = entry
            .references
            .iter()
            .map(|r| normalize_id(r))
            .filter(|r| !r.is_empty())
            .collect();

        if let Some(reply_to) = &entry.in_reply_to {
            let nid = normalize_id(reply_to);
            if !nid.is_empty() && !refs.contains(&nid) {
                refs.push(nid);
            }
        }

        // Ensure all referenced IDs have containers
        for rid in &refs {
            containers.entry(rid.clone()).or_insert_with(|| Container {
                entry_index: None,
                message_id: rid.clone(),
                parent: None,
                children: Vec::new(),
            });
        }

        // Link the chain: refs[0]→refs[1]→...→refs[n]→mid
        let mut chain: Vec<String> = refs;
        chain.push(mid.clone());

        for window in chain.windows(2) {
            let parent_id = &window[0];
            let child_id = &window[1];

            if parent_id == child_id {
                continue;
            }

            // Already linked this way: the usual case, since every reply
            // repeats the whole chain of its ancestors in `References`.
            // Re-checking each of those links made a 2000-message chain take
            // seconds.
            let (already_linked, child_is_leaf) = match containers.get(child_id) {
                Some(child) => (
                    child.parent.as_deref() == Some(parent_id.as_str()),
                    child.children.is_empty(),
                ),
                None => continue,
            };
            if already_linked {
                continue;
            }

            // Check for cycles before linking. A container without children
            // is nobody's ancestor, so it cannot close a loop.
            if !child_is_leaf && would_create_cycle(&containers, parent_id, child_id) {
                continue;
            }

            // Remove child from its old parent (if any)
            if let Some(old_parent_id) = containers.get(child_id).and_then(|c| c.parent.clone()) {
                if let Some(old_parent) = containers.get_mut(&old_parent_id) {
                    old_parent.children.retain(|c| c != child_id);
                }
            }

            // Set new parent. The child is in a parent's `children` exactly
            // when that is its `parent`, and it was not ours until now, so
            // there is nothing to search for before pushing (searching made
            // one message with 50 000 direct replies quadratic).
            if let Some(child) = containers.get_mut(child_id) {
                child.parent = Some(parent_id.clone());
            }
            if let Some(parent) = containers.get_mut(parent_id) {
                parent.children.push(child_id.clone());
            }
        }
    }

    // Step 3: Find root containers (no parent).
    let root_ids: Vec<String> = containers
        .values()
        .filter(|c| c.parent.is_none())
        .map(|c| c.message_id.clone())
        .collect();

    // Step 4: Prune empty containers with a single child — promote the child.
    // (We skip full pruning for simplicity and just collect threads from roots.)

    // Step 5: Merge roots that belong together.
    //
    // The mailbox's own conversation id wins when it has one (`X-GM-THRID`, in
    // Gmail and Google Groups exports): it is exact, where merging by
    // normalized subject both over-merges (every "Hello" becomes one thread)
    // and under-merges (a reply whose subject was edited splits off).
    // Messages without an id keep the subject heuristic.
    // Keyed by conversation id or subject; the value keeps the subject to show
    // alongside the roots, since the key is no longer always the subject.
    let mut subject_map: HashMap<String, (String, Vec<String>)> = HashMap::new();
    for rid in &root_ids {
        let subject = root_subject(rid, &containers, entries);
        // NUL never occurs in a subject, so an id key can never collide with one.
        let key = match root_thread_id(rid, &containers, entries) {
            Some(tid) => format!("\u{0}thrid\u{0}{tid}"),
            None => subject.clone(),
        };
        subject_map
            .entry(key)
            .or_insert_with(|| (subject, Vec::new()))
            .1
            .push(rid.clone());
    }

    // Build Thread objects
    let mut threads: Vec<Thread> = Vec::new();

    for (subject, group_root_ids) in subject_map.values() {
        let mut nodes: Vec<(usize, usize)> = Vec::new();
        let mut oldest = DateTime::<Utc>::MAX_UTC;
        let mut newest = DateTime::<Utc>::MIN_UTC;

        for rid in group_root_ids {
            flatten(
                rid,
                &containers,
                entries,
                &mut nodes,
                &mut oldest,
                &mut newest,
            );
        }

        if nodes.is_empty() {
            continue;
        }

        // Sort nodes within thread by date
        nodes.sort_by(|a, b| entries[a.0].date.cmp(&entries[b.0].date));

        threads.push(Thread {
            root_message_id: group_root_ids[0].clone(),
            subject: subject.clone(),
            total_count: nodes.len(),
            date_range: (oldest, newest),
            nodes,
        });
    }

    // Sort threads by newest message date (descending)
    threads.sort_by_key(|t| std::cmp::Reverse(t.date_range.1));

    threads
}

/// Flatten visible indices from threads into a single list with depth info.
///
/// Returns `(entry_index, depth)` pairs suitable for display in the mail list.
pub fn flatten_threads_to_indices(threads: &[Thread]) -> Vec<(usize, usize)> {
    let mut result = Vec::new();
    for thread in threads {
        result.extend_from_slice(&thread.nodes);
    }
    result
}

/// Check if making `parent_id` the parent of `child_id` would create a cycle.
fn would_create_cycle(
    containers: &HashMap<String, Container>,
    parent_id: &str,
    child_id: &str,
) -> bool {
    // Walk up from parent_id; if we reach child_id, it's a cycle
    let mut current = Some(parent_id);
    let mut depth = 0usize;
    while let Some(id) = current {
        if id == child_id {
            return true;
        }
        depth += 1;
        if depth > MAX_CYCLE_WALK {
            // Longer than any real conversation: refuse the link rather
            // than keep walking.
            return true;
        }
        current = containers.get(id).and_then(|c| c.parent.as_deref());
    }
    false
}

/// Longest ancestor chain [`would_create_cycle`] follows.
///
/// It used to be 100, and giving up meant refusing the link: a real thread
/// deeper than that was cut into pieces of 100 messages. The walk only runs
/// when a message that already has replies gets a new parent, so a generous
/// limit costs nothing on ordinary mailboxes.
const MAX_CYCLE_WALK: usize = 100_000;

/// Flatten a container and its descendants into `(entry_index, depth)`,
/// in pre-order with siblings sorted by date.
///
/// Iterative with an explicit stack: `References` chains come from the
/// mailbox, so a crafted (or just very long) thread can nest thousands of
/// levels deep, and recursing once per level overflowed the stack — an abort
/// the panic hook never sees, leaving the terminal in raw mode.
fn flatten(
    root_id: &str,
    containers: &HashMap<String, Container>,
    entries: &[MailEntry],
    out: &mut Vec<(usize, usize)>,
    oldest: &mut DateTime<Utc>,
    newest: &mut DateTime<Utc>,
) {
    let date_of = |id: &str| {
        containers
            .get(id)
            .and_then(|c| c.entry_index)
            .map(|i| entries[i].date)
    };

    // Cycles are rejected while linking, but a revisit would now loop forever
    // instead of overflowing, so guard it here too.
    let mut visited: HashSet<&str> = HashSet::new();
    let mut stack: Vec<(&str, usize)> = vec![(root_id, 0)];
    while let Some((id, depth)) = stack.pop() {
        if !visited.insert(id) {
            continue;
        }
        let Some(container) = containers.get(id) else {
            continue;
        };

        if let Some(idx) = container.entry_index {
            out.push((idx, depth));
            let d = entries[idx].date;
            if d < *oldest {
                *oldest = d;
            }
            if d > *newest {
                *newest = d;
            }
        }

        let child_depth = if container.entry_index.is_some() {
            depth + 1
        } else {
            depth
        };

        // Sort children by date, then push them newest-first so the oldest
        // pops next and pre-order is preserved.
        let mut children: Vec<&str> = container.children.iter().map(String::as_str).collect();
        children.sort_by_key(|c| date_of(c));
        stack.extend(children.into_iter().rev().map(|c| (c, child_depth)));
    }
}

/// Get the normalized subject for a root container.
fn root_subject(
    root_id: &str,
    containers: &HashMap<String, Container>,
    entries: &[MailEntry],
) -> String {
    if let Some(c) = containers.get(root_id) {
        if let Some(idx) = c.entry_index {
            return normalize_subject(&entries[idx].subject);
        }
        // If root has no message, try first child
        for child_id in &c.children {
            if let Some(child) = containers.get(child_id.as_str()) {
                if let Some(idx) = child.entry_index {
                    return normalize_subject(&entries[idx].subject);
                }
            }
        }
    }
    String::new()
}

/// Explicit conversation id for a root container, from its own message or —
/// when the root is an empty placeholder — its first child with a message.
///
/// Mirrors [`root_subject`], which resolves the same way.
fn root_thread_id(
    root_id: &str,
    containers: &HashMap<String, Container>,
    entries: &[MailEntry],
) -> Option<String> {
    let c = containers.get(root_id)?;
    if let Some(idx) = c.entry_index {
        return entries.get(idx).and_then(|e| e.thread_id.clone());
    }
    for child_id in &c.children {
        if let Some(child) = containers.get(child_id.as_str()) {
            if let Some(idx) = child.entry_index {
                return entries.get(idx).and_then(|e| e.thread_id.clone());
            }
        }
    }
    None
}

/// Normalize a Message-ID by stripping angle brackets and whitespace.
///
/// NUL characters are removed: the keys the algorithm invents for messages
/// without an id, or with a repeated one, start with NUL, and a real id must
/// never be able to spell one of them.
fn normalize_id(id: &str) -> String {
    id.trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim()
        .replace('\u{0}', "")
}

/// Normalize a subject for grouping: strip Re:/Fwd: prefixes, lowercase.
fn normalize_subject(subject: &str) -> String {
    let mut s = subject.trim();
    loop {
        // Compare only the short prefix case-insensitively rather than
        // lowercasing the whole (possibly long) subject on every iteration —
        // otherwise a subject like "Re:"×N is O(n²). `get(..n)` also keeps the
        // slice on a char boundary for non-ASCII subjects.
        let stripped = if s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("re:")) {
            &s[3..]
        } else if s.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("fwd:")) {
            &s[4..]
        } else if s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("fw:")) {
            &s[3..]
        } else {
            break;
        };
        s = stripped.trim_start();
    }
    s.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::address::EmailAddress;
    use chrono::TimeZone;

    fn make_entry(
        idx: u64,
        message_id: &str,
        in_reply_to: Option<&str>,
        references: Vec<&str>,
        subject: &str,
        date: DateTime<Utc>,
    ) -> MailEntry {
        MailEntry {
            offset: idx * 1000,
            length: 500,
            date,
            tz_offset: 0,
            from: EmailAddress {
                display_name: String::new(),
                address: format!("user{}@example.com", idx),
            },
            to: Vec::new(),
            cc: Vec::new(),
            subject: subject.to_string(),
            message_id: message_id.to_string(),
            in_reply_to: in_reply_to.map(String::from),
            references: references.into_iter().map(String::from).collect(),
            has_attachments: false,
            content_type: "text/plain".to_string(),
            text_size: 100,
            labels: Vec::new(),
            thread_id: None,
            sequence: idx,
        }
    }

    #[test]
    fn test_duplicate_message_id_keeps_both_messages() {
        // A mailbox can hold the same Message-ID twice (a copy of a message
        // that was also delivered through a list). The later copy used to take
        // over the first one's container, dropping a message from the view.
        let now = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        let entries = vec![
            make_entry(0, "<same@example.invalid>", None, vec![], "Hello", now),
            make_entry(1, "<same@example.invalid>", None, vec![], "Hello", now),
        ];
        let nodes = flatten_threads_to_indices(&build_threads(&entries));
        assert_eq!(nodes.len(), 2, "neither copy may disappear");
        let shown: Vec<usize> = nodes.iter().map(|(i, _)| *i).collect();
        assert!(shown.contains(&0) && shown.contains(&1));
    }

    /// Every entry index must appear exactly once in the threaded view.
    fn assert_all_shown(entries: &[MailEntry]) {
        let mut shown: Vec<usize> = flatten_threads_to_indices(&build_threads(entries))
            .iter()
            .map(|(i, _)| *i)
            .collect();
        shown.sort_unstable();
        assert_eq!(shown, (0..entries.len()).collect::<Vec<_>>());
    }

    #[test]
    fn test_synthcollide_forged_id_cannot_hide_message() {
        // A message without a Message-ID gets an invented key. A sender who
        // writes that key as their Message-ID (or references it) must not
        // take over the container and hide either message.
        let now = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        for forged in ["<__synth_1__>", "<\u{0}synth\u{0}1>"] {
            let entries = vec![
                make_entry(0, forged, None, vec![], "Forged", now),
                make_entry(1, "", None, vec![], "No id", now),
                make_entry(2, "<r@x>", Some(forged), vec![forged], "Re: Forged", now),
            ];
            assert_all_shown(&entries);
        }
    }

    #[test]
    fn test_dupcollide_forged_id_cannot_hide_message() {
        // The key given to the second copy of a repeated Message-ID must not
        // be one an earlier message could have claimed.
        let now = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        for forged in ["<__dup_2__>", "<\u{0}dup\u{0}2>"] {
            let entries = vec![
                make_entry(0, forged, None, vec![], "Forged", now),
                make_entry(1, "<same@x>", None, vec![], "Hello", now),
                make_entry(2, "<same@x>", None, vec![], "Hello", now),
            ];
            assert_all_shown(&entries);
        }
    }

    #[test]
    fn test_thread_id_separates_same_subject_conversations() {
        let now = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        let mut a = make_entry(0, "<a@example.invalid>", None, vec![], "Hello", now);
        let mut b = make_entry(1, "<b@example.invalid>", None, vec![], "Hello", now);
        // Subject alone merges them; the explicit ids must not.
        assert_eq!(build_threads(&[a.clone(), b.clone()]).len(), 1);
        a.thread_id = Some("111".to_string());
        b.thread_id = Some("222".to_string());
        assert_eq!(build_threads(&[a, b]).len(), 2);
    }

    #[test]
    fn test_long_chain_with_full_references_is_one_thread_and_fast() {
        // Oldest first, each message listing every ancestor in References —
        // what a mailing-list archive looks like. This used to take seconds
        // (every link re-checked for every message) and, past 100 levels,
        // the thread was cut into pieces.
        let base = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        let n: u64 = 1_500;
        let ids: Vec<String> = (0..n).map(|i| format!("<c{i}@example.invalid>")).collect();
        let entries: Vec<MailEntry> = (0..n)
            .map(|i| {
                let refs: Vec<&str> = ids[..i as usize].iter().map(String::as_str).collect();
                let date = base + chrono::Duration::seconds(i as i64);
                make_entry(i, &ids[i as usize], None, refs, "Chain", date)
            })
            .collect();
        let started = std::time::Instant::now();
        let threads = build_threads(&entries);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(30),
            "took {:?}",
            started.elapsed()
        );
        assert_eq!(threads.len(), 1);
        let nodes = flatten_threads_to_indices(&threads);
        assert_eq!(nodes.len(), n as usize);
        assert_eq!(nodes.iter().map(|(_, d)| *d).max(), Some(n as usize - 1));
    }

    #[test]
    fn test_many_direct_replies_to_one_message() {
        let base = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        let n: u64 = 30_000;
        let mut entries = vec![make_entry(0, "<root@x>", None, vec![], "Poll", base)];
        entries.extend((1..n).map(|i| {
            let id = format!("<r{i}@x>");
            let date = base + chrono::Duration::seconds(i as i64);
            make_entry(i, &id, Some("<root@x>"), vec![], "Re: Poll", date)
        }));
        let started = std::time::Instant::now();
        let threads = build_threads(&entries);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(30),
            "took {:?}",
            started.elapsed()
        );
        assert_eq!(threads.len(), 1);
        let nodes = flatten_threads_to_indices(&threads);
        assert_eq!(nodes.len(), n as usize);
        assert_eq!(
            nodes.iter().filter(|(_, d)| *d == 1).count(),
            n as usize - 1
        );
    }

    #[test]
    fn test_reference_cycles_are_still_refused() {
        let base = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        // a replies to b, b replies to c, c replies to a.
        let entries = vec![
            make_entry(0, "<a@x>", Some("<b@x>"), vec![], "Loop", base),
            make_entry(1, "<b@x>", Some("<c@x>"), vec![], "Loop", base),
            make_entry(2, "<c@x>", Some("<a@x>"), vec![], "Loop", base),
        ];
        let nodes = flatten_threads_to_indices(&build_threads(&entries));
        let mut seen: Vec<usize> = nodes.iter().map(|(i, _)| *i).collect();
        seen.sort_unstable();
        assert_eq!(seen, vec![0, 1, 2], "every message appears exactly once");
    }

    #[test]
    fn test_deep_reply_chain_does_not_overflow_stack() {
        // Each message replies to the one before, listed newest-first. The
        // recursive flatten used one stack frame per level and aborted the
        // whole process on a chain like this.
        let base = Utc.with_ymd_and_hms(2015, 4, 16, 9, 0, 0).unwrap();
        let n: u64 = 20_000;
        let ids: Vec<String> = (0..n).map(|i| format!("<m{i}@example.invalid>")).collect();
        let entries: Vec<MailEntry> = (0..n)
            .rev()
            .map(|i| {
                let parent = i.checked_sub(1).map(|p| ids[p as usize].as_str());
                let date = base + chrono::Duration::seconds(i as i64);
                make_entry(i, &ids[i as usize], parent, vec![], "Chain", date)
            })
            .collect();
        let nodes = flatten_threads_to_indices(&build_threads(&entries));
        assert_eq!(nodes.len(), n as usize);
        let max_depth = nodes.iter().map(|(_, d)| *d).max().unwrap_or(0);
        assert!(
            max_depth > 1_000,
            "chain should nest deeply, got {max_depth}"
        );
    }

    #[test]
    fn test_normalize_subject() {
        assert_eq!(normalize_subject("Hello"), "hello");
        assert_eq!(normalize_subject("Re: Hello"), "hello");
        assert_eq!(normalize_subject("Re: Re: Hello"), "hello");
        assert_eq!(normalize_subject("Fwd: Hello"), "hello");
        assert_eq!(normalize_subject("FW: Re: Hello"), "hello");
        // Many prefixes still collapse (and now in linear, not quadratic, time).
        let many = "Re: ".repeat(50) + "Hello";
        assert_eq!(normalize_subject(&many), "hello");
        // A non-ASCII subject must not panic on the prefix boundary check.
        assert_eq!(normalize_subject("Café con leña"), "café con leña");
    }

    #[test]
    fn test_normalize_id() {
        assert_eq!(normalize_id("<msg001@example.com>"), "msg001@example.com");
        assert_eq!(normalize_id("msg001@example.com"), "msg001@example.com");
        assert_eq!(normalize_id("  <msg@ex.com>  "), "msg@ex.com");
        assert_eq!(normalize_id("<\u{0}synth\u{0}1>"), "synth1");
    }

    #[test]
    fn test_empty_entries() {
        let threads = build_threads(&[]);
        assert!(threads.is_empty());
    }

    #[test]
    fn test_single_message_thread() {
        let entries = vec![make_entry(
            0,
            "<msg001@ex.com>",
            None,
            vec![],
            "Hello",
            Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
        )];
        let threads = build_threads(&entries);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].total_count, 1);
        assert_eq!(threads[0].nodes[0], (0, 0));
    }

    #[test]
    fn test_simple_reply_thread() {
        let entries = vec![
            make_entry(
                0,
                "<msg001@ex.com>",
                None,
                vec![],
                "Hello",
                Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
            ),
            make_entry(
                1,
                "<msg002@ex.com>",
                Some("<msg001@ex.com>"),
                vec!["<msg001@ex.com>"],
                "Re: Hello",
                Utc.with_ymd_and_hms(2024, 1, 1, 11, 0, 0).unwrap(),
            ),
        ];
        let threads = build_threads(&entries);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].total_count, 2);
        // Root at depth 0, reply at depth 1
        assert_eq!(threads[0].nodes[0].0, 0);
        assert_eq!(threads[0].nodes[0].1, 0);
        assert_eq!(threads[0].nodes[1].0, 1);
        assert_eq!(threads[0].nodes[1].1, 1);
    }

    #[test]
    fn test_unrelated_messages_are_separate_threads() {
        let entries = vec![
            make_entry(
                0,
                "<msg001@ex.com>",
                None,
                vec![],
                "Topic A",
                Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
            ),
            make_entry(
                1,
                "<msg002@ex.com>",
                None,
                vec![],
                "Topic B",
                Utc.with_ymd_and_hms(2024, 1, 1, 11, 0, 0).unwrap(),
            ),
        ];
        let threads = build_threads(&entries);
        assert_eq!(threads.len(), 2);
    }

    #[test]
    fn test_deep_thread_chain() {
        let entries = vec![
            make_entry(
                0,
                "<a@ex.com>",
                None,
                vec![],
                "Topic",
                Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
            ),
            make_entry(
                1,
                "<b@ex.com>",
                Some("<a@ex.com>"),
                vec!["<a@ex.com>"],
                "Re: Topic",
                Utc.with_ymd_and_hms(2024, 1, 1, 11, 0, 0).unwrap(),
            ),
            make_entry(
                2,
                "<c@ex.com>",
                Some("<b@ex.com>"),
                vec!["<a@ex.com>", "<b@ex.com>"],
                "Re: Re: Topic",
                Utc.with_ymd_and_hms(2024, 1, 1, 12, 0, 0).unwrap(),
            ),
        ];
        let threads = build_threads(&entries);
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].total_count, 3);
        // depths: 0, 1, 2
        assert_eq!(threads[0].nodes[0].1, 0);
        assert_eq!(threads[0].nodes[1].1, 1);
        assert_eq!(threads[0].nodes[2].1, 2);
    }

    #[test]
    fn test_subject_grouping() {
        // Two messages with same subject but no references should still be grouped
        let entries = vec![
            make_entry(
                0,
                "<a@ex.com>",
                None,
                vec![],
                "Meeting",
                Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
            ),
            make_entry(
                1,
                "<b@ex.com>",
                None,
                vec![],
                "Re: Meeting",
                Utc.with_ymd_and_hms(2024, 1, 1, 11, 0, 0).unwrap(),
            ),
        ];
        let threads = build_threads(&entries);
        // Should be merged into one thread by subject
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].total_count, 2);
    }

    #[test]
    fn test_flatten_threads_to_indices() {
        let entries = vec![
            make_entry(
                0,
                "<a@ex.com>",
                None,
                vec![],
                "Topic",
                Utc.with_ymd_and_hms(2024, 1, 1, 10, 0, 0).unwrap(),
            ),
            make_entry(
                1,
                "<b@ex.com>",
                Some("<a@ex.com>"),
                vec!["<a@ex.com>"],
                "Re: Topic",
                Utc.with_ymd_and_hms(2024, 1, 1, 11, 0, 0).unwrap(),
            ),
        ];
        let threads = build_threads(&entries);
        let flat = flatten_threads_to_indices(&threads);
        assert_eq!(flat.len(), 2);
    }
}
