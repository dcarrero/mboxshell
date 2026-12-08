//! End-to-end tests of `mboxshell export` run as a binary.

use std::path::Path;
use std::process::{Command, Output};

/// One message with an attachment, written with a `+0100` offset.
const MBOX: &str = "From a@example.com Thu Jan 04 10:00:00 2024\n\
From: Alice <a@example.com>\n\
To: b@example.com\n\
Subject: Report\n\
Date: Thu, 04 Jan 2024 10:00:00 +0100\n\
Message-ID: <one@example.com>\n\
MIME-Version: 1.0\n\
Content-Type: multipart/mixed; boundary=\"b\"\n\
\n\
--b\n\
Content-Type: text/plain; charset=utf-8\n\
\n\
See attached.\n\
--b\n\
Content-Type: text/plain\n\
Content-Disposition: attachment; filename=\"notes.txt\"\n\
\n\
notes\n\
--b--\n\
";

/// Run the binary with a private config, so the index and its key go to
/// `dir` and never to the user's cache.
fn run(dir: &Path, args: &[&str]) -> Output {
    let config = dir.join("config.toml");
    let cache = dir.join("cache");
    std::fs::write(
        &config,
        format!("[general]\ncache_dir = {:?}\n", cache.to_string_lossy()),
    )
    .unwrap();
    Command::new(env!("CARGO_BIN_EXE_mboxshell"))
        .args(["--lang", "en"])
        .args(args)
        .env("MBOXSHELL_CONFIG", &config)
        .output()
        .unwrap()
}

#[test]
fn several_formats_in_one_pass() {
    let tmp = tempfile::tempdir().unwrap();
    let mbox = tmp.path().join("mail.mbox");
    std::fs::write(&mbox, MBOX).unwrap();
    let out = tmp.path().join("out");

    // Comma-separated and repeated values mix; the repeated `html` is done once.
    let result = run(
        tmp.path(),
        &[
            "export",
            "-f",
            "html,csv",
            "-f",
            "attachments",
            "-f",
            "html",
            "--dirname",
            "seq-no",
            "-o",
            out.to_str().unwrap(),
            mbox.to_str().unwrap(),
        ],
    );
    assert!(result.status.success(), "{result:?}");
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert_eq!(stdout.matches("(html)").count(), 1, "{stdout}");

    let html = std::fs::read_to_string(out.join("1.html")).unwrap();
    // Issue #62: the sender's offset, not the UTC conversion.
    assert!(html.contains("Thu, 04 Jan 2024 10:00:00 +0100"), "{html}");
    let csv = std::fs::read_to_string(out.join("export.csv")).unwrap();
    assert!(csv.contains("2024-01-04 10:00:00"), "{csv}");
    assert_eq!(
        std::fs::read_to_string(out.join("1/notes.txt")).unwrap(),
        "notes"
    );
}

#[test]
fn several_formats_refuse_a_file_as_output() {
    let tmp = tempfile::tempdir().unwrap();
    let mbox = tmp.path().join("mail.mbox");
    std::fs::write(&mbox, MBOX).unwrap();
    let file = tmp.path().join("export.csv");
    std::fs::write(&file, "").unwrap();

    let result = run(
        tmp.path(),
        &[
            "export",
            "-f",
            "csv,html",
            "-o",
            file.to_str().unwrap(),
            mbox.to_str().unwrap(),
        ],
    );
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("must be a folder"));
}

#[test]
fn single_csv_still_writes_the_named_file() {
    let tmp = tempfile::tempdir().unwrap();
    let mbox = tmp.path().join("mail.mbox");
    std::fs::write(&mbox, MBOX).unwrap();
    let file = tmp.path().join("list.csv");

    let result = run(
        tmp.path(),
        &[
            "export",
            "-f",
            "csv",
            "-o",
            file.to_str().unwrap(),
            mbox.to_str().unwrap(),
        ],
    );
    assert!(result.status.success(), "{result:?}");
    assert!(file.is_file());
}
