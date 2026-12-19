# mboxShell — User Manual

> Complete guide to every feature of `mboxShell`, the fast terminal MBOX viewer.
> **Applies to mboxShell v1.2.2.**
> Spanish version: [MANUAL-ES.md](MANUAL-ES.md) · Short overview: [../README.md](../README.md) · Changes: [../CHANGELOG.md](../CHANGELOG.md)

`mboxShell` opens, searches and exports `.mbox` files of any size (50 GB+) from the terminal, without ever loading the whole file into memory and **without ever modifying the source file** (it is strictly read-only).

---

## Table of contents

1. [Core concepts](#1-core-concepts)
2. [Installation](#2-installation)
3. [Quick start](#3-quick-start)
4. [Command-line reference](#4-command-line-reference)
5. [The terminal UI (TUI)](#5-the-terminal-ui-tui)
6. [Keyboard shortcuts](#6-keyboard-shortcuts)
7. [Search](#7-search)
8. [Export & extraction](#8-export--extraction)
9. [Configuration file](#9-configuration-file)
10. [Environment variables](#10-environment-variables)
11. [Language / internationalization](#11-language--internationalization)
12. [Shell completions & man page](#12-shell-completions--man-page)
13. [Performance & limits](#13-performance--limits)
14. [Troubleshooting & FAQ](#14-troubleshooting--faq)

---

## 1. Core concepts

| Concept | What it means |
|---------|---------------|
| **Read-only** | mboxShell never writes to your `.mbox`. Exports and merges always go to new files you specify. |
| **Streaming I/O** | The file is read in chunks (128 KB buffer by default). A 100 GB mailbox uses roughly the same RAM as a 1 GB one. |
| **Binary index** | On first open, an index file `<name>.mboxshell.idx` is created next to the MBOX. It holds compact metadata (sender, subject, date, offsets) so subsequent opens take under a second. |
| **Index validation** | The index is tied to the source via file size, modification time and a SHA-256 of the file's first bytes. If the MBOX changes, the index is rebuilt automatically. It is also signed (HMAC-SHA256) with a key private to your user account, so an index that arrives together with a mailbox — in an archive, a shared folder — is never trusted: it is rebuilt from the mailbox itself. |
| **On-demand bodies** | Message bodies are decoded only when you open a message, then kept in a small LRU cache (50 messages by default). |
| **Gmail labels** | `X-Gmail-Labels` headers (from Google Takeout) are surfaced as virtual folders in a sidebar. |
| **Google Groups** | A Takeout archive also exports every group you own as its own mailbox. mboxShell names it after the group and uses the group as a virtual label — see [Google Groups mailboxes](GOOGLE-GROUPS.md). |

### Supported input formats

| Format | Path | Notes |
|--------|------|-------|
| MBOX (mboxrd / mboxo) | `file.mbox` | Google Takeout, Thunderbird, Unix servers |
| Google Groups export | `<group>@googlegroups.com/topics.mbox` | Inside a Takeout archive; file name is localised (`temas.mbox`, …) |

Only MBOX files can be opened. A single `.eml` message or a folder of them is not read yet: pointing mboxshell at one reports that it is not an MBOX mailbox. (Exporting **to** EML, Maildir and other formats is covered in [Export](#8-export--extraction).)

---

## 2. Installation

### Pre-built binaries (recommended)

Download the binary for your platform from the [Releases](https://github.com/dcarrero/mboxshell/releases) page:

| Platform | Binary |
|----------|--------|
| Linux x86_64 | `mboxshell-linux-x86_64` |
| Linux ARM64 | `mboxshell-linux-aarch64` |
| Linux RISC-V 64 | `mboxshell-linux-riscv64` |
| FreeBSD x86_64 | `mboxshell-freebsd-x86_64` |
| macOS Intel | `mboxshell-macos-x86_64` |
| macOS Apple Silicon | `mboxshell-macos-aarch64` |
| Windows x86_64 | `mboxshell-windows-x86_64.exe` |
| Windows ARM64 | `mboxshell-windows-arm64.exe` |

```bash
# Linux / macOS
chmod +x mboxshell-*
sudo mv mboxshell-* /usr/local/bin/mboxshell      # system-wide
# or:
mv mboxshell-* ~/.local/bin/mboxshell              # current user
```

On Windows, move the `.exe` into a folder on your `PATH`, or run it directly.

### Build from source

Requires [Rust](https://www.rust-lang.org/tools/install) 1.88 or later.

```bash
git clone https://github.com/dcarrero/mboxshell.git
cd mboxshell
cargo build --release
sudo cp target/release/mboxshell /usr/local/bin/
```

### Install via Cargo

```bash
cargo install mboxshell                 # from crates.io
cargo binstall mboxshell                # or fetch the release binary, no compiling
cargo install --git https://github.com/dcarrero/mboxshell.git   # latest main
```

> **macOS GUI alternative:** if you prefer a native graphical app, see [mboxViewer](https://mboxviewerpro.com) — same parsing engine, desktop interface.

---

## 3. Quick start

```bash
# Open a mailbox in the interactive viewer (default action)
mboxshell mail.mbox

# Build the index and print statistics
mboxshell index mail.mbox
mboxshell stats mail.mbox

# Search from the command line
mboxshell search mail.mbox "from:user@gmail.com date:2024"

# Export to individual .eml files
mboxshell export mail.mbox --format eml --output ./emails/

# Export just the matching messages as a new mailbox
mboxshell export mail.mbox --format mbox --query "subject:invoice" -o invoices.mbox

# Extract every attachment
mboxshell attachments mail.mbox --output ./attachments/

# ...one folder per message, named by its position in the mailbox (0001, 0002…)
mboxshell attachments mail.mbox --output ./attachments/ --dirname seq-no

# Merge several mailboxes into one, dropping duplicates
mboxshell merge a.mbox b.mbox -o merged.mbox
```

---

## 4. Command-line reference

General form:

```
mboxshell [GLOBAL FLAGS] [COMMAND] [ARGS]
mboxshell [GLOBAL FLAGS] <FILE>        # no command = open <FILE> in the TUI
```

### Global flags

| Flag | Description |
|------|-------------|
| `-f`, `--force` | Force a full index rebuild even if a valid index exists. Accepted before the subcommand (`mboxshell -f index x.mbox`) or after it (`mboxshell index x.mbox -f`). In `export`, `-f` means `--format`, so there use `--force` in full. |
| `-v`, `-vv`, `-vvv` | Increase log verbosity (`info`, `debug`, `trace`) |
| `--lang <en\|es>` | Force the interface language (auto-detected from the locale by default) |
| `-h`, `--help` | Show help |
| `-V`, `--version` | Show version |

### Commands

| Command | Purpose |
|---------|---------|
| `mboxshell <FILE>` | Open an MBOX file in the TUI (default when no subcommand is given) |
| `open <path>` | Open an MBOX file in the TUI |
| `index <path>` | Build or rebuild the binary index (use `--force` to rebuild) |
| `stats <path> [--json]` | Print statistics (message count, date range, top senders, …) |
| `search <path> <query> [--json]` | Search and print matching messages |
| `export <path> -o <out> [options]` | Export messages (see below) |
| `merge <inputs...> -o <out> [--no-dedup] [--source-header]` | Merge several MBOX files into one |
| `attachments <path> -o <out> [--dirname dts\|seq-no\|seq-no0] [--seq-width N]` | Extract all attachments into a directory, one folder per message |
| `completions <shell>` | Print shell completion script (`bash`, `zsh`, `fish`, `powershell`, `elvish`) |
| `manpage` | Print a man page to stdout |
| `config [path\|show\|defaults]` | Print where the config file is, its contents or the defaults (see [Configuration file](#9-configuration-file)) |

#### `export` options

| Option | Description |
|--------|-------------|
| `-f`, `--format <fmt>` | `eml` (default), `csv`, `txt` (or `text`), `html`, `mbox`, `maildir`, `attachments`. Several formats are written in one pass, repeated (`-f html -f csv`) or comma-separated (`-f html,csv,attachments`): the mailbox is indexed, opened and searched once. |
| `-o`, `--output <path>` | Output directory (per-message formats) or file (`csv`, `mbox`) — **required**. Given a directory, `csv`/`mbox` write `export.csv` / `export.mbox` inside it. With several formats it is always a directory, and they all write into it. |
| `--query <q>` | Only export messages matching this [search query](#7-search) |
| `--qp` | Re-encode 8-bit text as quoted-printable so the `.eml` is pure 7-bit ASCII (helps strict tools like `eml-extractor`). **EML only.** |
| `--raw-html` | Keep the original HTML body **unsanitized** (scripts, `on*`, iframes preserved). For local archival only — never serve these files. **HTML only.** |
| `--allow-remote-images` | Keep remote images (`http(s)://`) in sanitized HTML exports. They are **blocked by default**: opening the file would fetch them, and tracking pixels tell the sender when and from where the message was read. A note at the top of each page says how many were blocked. **HTML only.** |
| `--no-inline-images` | Leave out the images the message shows inline (`<img src="cid:…">`). By default they are **embedded in the page** as `data:` URIs, so it shows them with no file next to it. They come from the message itself, so nothing is fetched, and only PNG, JPEG, GIF and WebP are embedded, recognised by their bytes rather than by the type the sender declared (an SVG can carry scripts). Not with `--raw-html`, which keeps the `cid:` references as they were. **HTML only.** |
| `--dirname dts\|seq-no\|seq-no0`, `--seq-width N` | Name the files like the `attachments` folders. `dts` (the default) keeps the usual names; `seq-no`/`seq-no0` name each file after its message's number (`0007.html` goes with folder `0007/`). TXT and HTML also print that folder under the attachment list. CSV gets a last column, `File`, with that name without extension (`0007`), so each row can be joined to its `.html`/`.eml` file; with `dts` the CSV has no such column, since a name shared by two messages gets a suffix only when the files are written. Defaults come from `attachment_dirname` / `attachment_seq_width`. **EML, TXT, HTML and CSV.** |
| `--force` | Rebuild the index first. Spelled out in full here: `-f` is `--format`. |

#### `stats` output

`attachments` names each message's folder after its date and subject (`20240305_090807_Invoice`) by default. With `--dirname seq-no` the folder is the message's position in the mailbox, counting from 1 (`seq-no0` counts from 0); the numbers are zero-padded to as many digits as the message count needs, or to at least `--seq-width N`. That position is the `index` field of `search --json` (which counts from 0), so a folder can be matched back to its message without guessing time zones or truncated subjects. `attachment_dirname` and `attachment_seq_width` in `[export]` set the defaults. `export` takes the same `--dirname` and `--seq-width`, and the same config defaults, so an exported message and its attachment folder share a name; the numbers are padded for the whole mailbox even when `--query` exports only a few messages.

Import the CSV's `File` column as text: pandas, Excel and other tools may read `0007` as the number 7, which no longer matches the file name. In pandas, use `pd.read_csv("index.csv", dtype={"File": "string"})`.

`stats` reports: file path and size, message count, date range (oldest/newest), index size, indexing time, count and percentage of messages with attachments, the number of duplicate `Message-ID`s (with the count of unique IDs), how many messages have no `Message-ID` (when it is 0 and there are no duplicates, the Message-ID works as a unique key for that mailbox), and the top 10 senders. Add `--json` for a machine-readable object.

#### Examples

```bash
mboxshell stats mail.mbox --json
mboxshell search mail.mbox "has:attachment subject:invoice" --json
mboxshell export mail.mbox -f csv -o summary.csv
mboxshell export mail.mbox -f eml -o ./out/ --query "from:boss after:2024-01-01" --qp
mboxshell export mail.mbox -f html -o ./html/ --raw-html
mboxshell export mail.mbox -f html,csv,attachments --dirname seq-no -o ./out/
mboxshell completions zsh > ~/.zfunc/_mboxshell
```

---

## 5. The terminal UI (TUI)

Launching `mboxshell <file>` (or `open`) starts the interactive viewer.

### Panels

- **Header bar** (top): file name and global context.
- **Message list**: virtual-scrolled table of messages (Date, From, Subject, Size). Only visible rows are rendered, so navigation is instant even on 500 000-message mailboxes.
- **Message view**: the decoded message. A scroll-position indicator appears in the bottom-right of its border — `[ All ]` when the whole body fits, `[ ↓ Top ]` at the start, `[ ↕ NN% ]` in the middle, `[ ↑ Bot ]` at the end.
- **Labels sidebar** (optional): Gmail labels / folders; select one to filter the list.
- **Status bar / search bar** (bottom): hints, search progress, or the active query.

### Layout modes

Switch any time with the number keys:

| Key | Layout |
|-----|--------|
| `1` | List only (full-screen list; `Enter` shows the message full-screen) |
| `2` | Horizontal split (list on top, message below) — default; `layout` in the config file picks another |
| `3` | Vertical split (list left, message right) |

### Message view modes

- **Default**: compact headers (Date, From, To, Cc, Subject) + decoded body, with URLs highlighted.
- `h` — toggle **full headers** (every raw header line).
- `r` — toggle **raw source** (the original message bytes).
- `H` — open the **HTML body in an external viewer** (see [`MBOXSHELL_HTML_VIEWER`](#10-environment-variables)).

### Reading long messages

Scroll the body **without leaving the list** using `Shift-↑` / `Shift-↓` (and `Shift-PageUp` / `Shift-PageDown`). The plain arrow keys keep navigating the list. The position indicator in the message border tells you at a glance whether there is more to read.

### Searching within a message

When a message is open and the **message view is focused** (press `Enter` to switch to it), press `/` to search inside the body, *less/vim* style:

- Type your term — every match is **highlighted live** as you type, and the view jumps to the first one.
- `Enter` confirms the search: the prompt closes but the highlights stay and the matches remain navigable.
- `n` / `N` move to the **next / previous** match, auto-scrolling to bring it into view; the focused match is emphasised.
- A `[ current/total ]` counter appears in the message border, next to the scroll indicator (e.g. `[ 3/12 ]`).
- `Esc` clears the matches; a second `Esc` returns to the list.

Matching is **case-insensitive** and Unicode-aware. This is separate from the global search: `/` from the list or sidebar still searches *across messages*; `/` with the message view focused searches *within the open body*.

### Labels sidebar

Press `l` to show / focus / hide the sidebar (only populated when the mailbox has `X-Gmail-Labels`). Selecting a label scopes the list to that label; subsequent searches stay within it.

### Threading

Press `t` to toggle the **conversation (threaded) view**, which groups messages into threads using the JWZ algorithm (the same one Netscape/Mozilla used). Press `t` again to return to the flat list.

### Marking messages

- `Space` — mark / unmark the current message.
- `*` — mark / unmark all visible messages.

Marks let you act on a selection (e.g. export).

### Attachments

Press `a` to open the attachment popup for the current message:

- `j` / `k` — move between attachments
- `Enter` — save the highlighted attachment
- `A` — save all attachments
- `Esc` / `a` — close

### Sorting

- `s` — cycle the sort column: Date → From → Subject → Size.
- `S` — toggle ascending / descending.

---

## 6. Keyboard shortcuts

### Global / message list

| Key | Action |
|-----|--------|
| `j` / `k` (or `↓` / `↑`) | Next / previous message |
| `g` / `G` (or `Home` / `End`) | First / last message |
| `PgDn` / `PgUp` | Page down / up |
| `Enter` | Open message / switch to message view |
| `Shift-↑` / `Shift-↓` | Scroll the selected message body (keeps list focus) |
| `Shift-PageUp` / `Shift-PageDown` | Page-scroll the message body |
| `Tab` / `Shift-Tab` | Cycle panel focus |
| `/` | Open the search bar |
| `f` | Open the search filter popup (`F` is a hidden alias) |
| `n` / `N` | Next / previous search result |
| `Space` | Mark / unmark message |
| `*` | Mark / unmark all |
| `s` / `S` | Cycle sort column / toggle sort direction |
| `e` | Export the current message (EML, TXT, CSV, attachments) |
| `a` | Show attachments |
| `t` | Toggle threaded (conversation) view |
| `l` | Show / focus / hide the labels sidebar (`L` alias) |
| `h` | Toggle full headers |
| `H` | Open the HTML body in an external viewer |
| `r` | Toggle raw message source |
| `1` / `2` / `3` | Layout: list only / horizontal split / vertical split |
| `?` | Help (scrolls with `j`/`k`, `PgUp`/`PgDn`, `g`/`G` when it does not fit) |
| `Esc` | Back to list / close popup |
| `q` or `Ctrl-C` | Quit (`Ctrl-C` works everywhere, including inside prompts and popups) |

### Message view — in-body search (press `/` with the message view focused)

The search prompt opens at the **top of the message panel**, next to the body.

| Key | Action |
|-----|--------|
| `/` | Open the in-body search prompt |
| *(type)* | Refine the query; matches highlight live and the view jumps to the first |
| `Ctrl-U` | Clear the query |
| `Enter` | Confirm — close the prompt, keep highlights and `n`/`N` navigation |
| `n` / `N` | Jump to the next / previous match (auto-scrolls to it) |
| `Esc` | Clear the matches; press again to return to the list |

### Search bar (after pressing `/`)

| Key | Action |
|-----|--------|
| *(type)* | Edit the query; the list filters live for metadata queries |
| `Ctrl-U` | Clear the query |
| `Enter` | Run the search (body/full-text searches run on a background thread). A filter it cannot read (`after:2024-13-45`, `size:big`) is reported instead of being ignored |
| `↑` / `↓` | Browse search history |
| `F1` | Open the help at the full list of search operators; `Esc` brings you back to the query |
| `Esc` | Cancel and restore the previous view |

### Search filter popup (after pressing `f`)

| Key | Action |
|-----|--------|
| `Tab` / `↑` / `↓` | Move between fields (`Shift-Tab` moves back) |
| `PgUp` / `PgDn` (or `Home` / `End`) | Jump to the first / last field |
| *(type)* | Fill the focused field (Text, From, To, Subject, dates…) |
| `Space` | Toggle the focused checkbox (`has:attachment`, *Search within previous results*) |
| `←` / `→` (or `j` / `k`) | Change the Size / Label selector value |
| `Enter` | Build the query and run it |
| `Esc` | Close the popup |

### Attachment popup (after pressing `a`)

| Key | Action |
|-----|--------|
| `j` / `k` | Move between attachments |
| `Enter` | Save the highlighted attachment |
| `A` | Save all |
| `Esc` / `a` | Close |

---

## 7. Search

mboxShell has one query language used by both the CLI `search` command and the in-app search bar / filter popup.

### Two engines

- **Metadata search** — matches subject, from, to, cc, labels, dates, size, attachments. Runs against the in-memory index, so it is instant (under ~200 ms even for a million messages) and filters the list *as you type*.
- **Full-text search** — triggered by `body:` or a bare free-text term. It streams the message bodies from disk, so it runs **on a background thread**: the UI stays responsive, shows live progress (`Searching message bodies N/M`), and can be cancelled with `Esc`.

### Query syntax

| Operator | Meaning | Example |
|----------|---------|---------|
| *(bare word)* | Search subject + from + to; a bare word also triggers a body scan on `Enter` | `invoice` |
| `from:` | Sender | `from:user@gmail.com` |
| `to:` | Recipient | `to:team@company.com` |
| `cc:` | Carbon copy | `cc:boss@company.com` |
| `subject:` | Subject line | `subject:budget` |
| `body:` | Full-text body search | `body:contract signed` |
| `label:` | Gmail label | `label:Inbox` |
| `filename:` | Attachment file name | `filename:report.pdf` |
| `id:` | Message-ID | `id:<abc@domain>` |
| `has:attachment` | Only messages with attachments | `has:attachment` |
| `has:no-attachment` | Only messages without attachments | `has:no-attachment` |
| `date:` | Exact day / month / year, or a range | `date:2024-01-15`, `date:2024-01`, `date:2024`, `date:2024-01-01..2024-06-30` |
| `before:` / `after:` | Open-ended date bounds. `after:` includes its day, `before:` does not, so the two together read as a half-open range | `before:2024-06-01`, `after:2024-01-01`, `after:2024-01-01 before:2025-01-01` (all of 2024) |
| `size:` | Size comparison | `size:>1mb`, `size:<100kb` |
| `"…"` | Quoted exact phrase | `subject:"monthly report"` |
| *(space)* | Implicit **AND** — all terms must match | `from:john subject:budget` |
| `OR` | Explicit **OR** — any of the joined terms matches. Binds tighter than the implicit AND | `from:alice OR from:bob` |
| `-` | **NOT** — exclude | `-subject:spam` |

### How `OR` combines with the rest

`OR` binds tighter than the space that means AND, so

```
from:alice OR from:bob subject:invoice
```

reads as **(**`from:alice` OR `from:bob`**)** AND `subject:invoice` — mail from either sender, but only about invoices. There are no parentheses: a query is a list of AND-ed groups, and `OR` is what puts two terms in the same group.

`OR` joins *terms*. The `date:`, `before:`, `after:`, `size:` and `has:` filters are always AND-ed on top, so an `OR` written next to one of them leaves it as a plain condition.

Dates are shown, and exported, as the `Date:` header writes them, in the sender's time zone (`10:00 +0100`). `date:`, `before:` and `after:` compare days in UTC, so a message sent just after midnight east of Greenwich can fall on the previous day for them.

Repeating a filter narrows instead of replacing: `after:2024-01-01 before:2025-01-01` is the whole of 2024, and `size:>1mb size:<5mb` is everything between 1 and 5 MB.

### Multi-word free text

A multi-word value in the popup's **Text** field (or a bare multi-word query) matches messages containing **all** the words (AND), searched across subject/from/to **and** the body — not the exact contiguous phrase. Use quotes (`"…"`) when you need the literal phrase.

### Search within previous results

In the filter popup, the **Search within previous results** checkbox confines the next query to the messages currently visible. It is a **persistent scoping mode**: once enabled it stays on across popup reopens, so you can iteratively refine (e.g. narrow by Subject, then by a body word, then by sender). The mode is dropped automatically only when the scope itself resets — when you change the sidebar label filter, or leave the search with `Esc`.

### CLI search

```bash
mboxshell search mail.mbox "from:user@gmail.com date:2024"
mboxshell search mail.mbox "has:attachment subject:invoice" --json
```

`mboxshell search --help` (and `export --help`, for `--query`) ends with the same operator list.

`--json` prints structured results for scripting.

---

## 8. Export & extraction

### Export formats

| Format | `--format` | Output | Notes |
|--------|-----------|--------|-------|
| EML | `eml` (default) | one `.eml` per message in the output directory | Add `--qp` for pure 7-bit ASCII bodies |
| CSV | `csv` | a single `.csv` summary file | UTF-8 with BOM (Excel-friendly); separator configurable |
| Plain text | `txt` / `text` | one `.txt` per message | Decoded text body |
| HTML | `html` | one standalone `.html` per message | Body sanitized, inline (`cid:`) images embedded (`--no-inline-images` leaves them out) and remote images blocked by default (`--allow-remote-images` keeps them); `--raw-html` keeps it untouched (local archival only) |
| MBOX | `mbox` | a single new `.mbox` mailbox | The selection written back out as a mailbox. Messages read from an MBOX are copied byte for byte; ones without an envelope line get a `From ` line and `From `-quoting synthesized. The source file is never modified. |
| Attachments | `attachments` | one folder per message with attachments | Same as the `attachments` command, but only for the messages `--query` selects. |
| Maildir | `maildir` | a Maildir directory (`cur/`, `new/`, `tmp/`) | One file per message in `cur/`, without the mbox `From ` line and with `>From ` quoting undone. `Status:`/`X-Status:` (and Gmail's `Opened`/`Starred` labels) become Maildir flags (`S`, `R`, `F`, `T`, `D`); file times are set to the message date. Exporting into an existing Maildir adds to it and never overwrites. On Windows the flag separator is `;` instead of `:`. |

Each HTML page starts with a visually hidden heading, `Email 0023 — 2024-03-05 09:08 — Subject`, and an invisible `__EMAIL_START_0023__` marker; the number is the message's position in the mailbox, counting from 1 (the same as `attachments --dirname seq-no`). If you convert the pages to PDF with a tool such as wkhtmltopdf and join them, the heading becomes a PDF bookmark per message and the marker shows where to split the document again. Screen readers get it as the page's main heading.

### PDF

mboxShell has no PDF output of its own, but its HTML export and attachment extraction are laid out so an external tool can finish the job. [pdf-toolkit](https://github.com/ggrothendieck/pdf-toolkit), a pure-Rust CLI written for exactly this, converts the pages to PDF, embeds each message's attachments and merges everything into one file:

```bash
mboxshell export -f html,attachments --dirname seq-no --output outdir mail.mbox
cd outdir
pdf-toolkit html2pdf .
pdf-toolkit attach-to-pdf . --level page
pdf-toolkit merge . -o combined.pdf
```

With `--dirname seq-no` the pages and the attachment folders share the numbering: message `0023` becomes `0023.html` and its attachments go to `0023/`, which is what `attach-to-pdf` expects. Use `--level page` when you merge, so every attachment stays pinned to its own message; with one PDF per message, `--level document` also works and more PDF viewers show it. See pdf-toolkit's README for its options and how it screens attachments.

Any other HTML-to-PDF converter works on the exported pages too; it just won't embed the attachments. Two options, each trading speed for fidelity differently:

```bash
cd outdir
# sghtmltopdf: pure Rust, no browser, fast; supports a subset of CSS
for f in *.html; do sghtmltopdf "$f" -o "${f%.html}.pdf"; done
# Headless Chromium/Chrome: renders email HTML best, but is slower
for f in *.html; do chromium --headless --no-pdf-header-footer --print-to-pdf="${f%.html}.pdf" "$f"; done
```

[sghtmltopdf](https://github.com/waka/sghtmltopdf) is a young project, so check the result on your own mail. wkhtmltopdf also still works, but it was archived in 2023. Remote images are blocked in the HTML export by default (`--allow-remote-images` or `--raw-html` let them through), so none of these tools fetches anything from the network unless you allow it.

If you prefer a graphical app, [Mbox Viewer Pro](https://mboxviewerpro.com) for Mac, Windows and Linux (beta) exports messages to PDF directly.

Combine with `--query` to export only matching messages:

```bash
mboxshell export mail.mbox -f eml -o ./out/ --query "label:Important after:2023-01-01"
```

`--format mbox` plus `--query` is the handover flow: filter a large archive down to the messages
that actually belong in a delivery — a legal request, a records request, a mailbox someone else
has to read — and produce a mailbox containing only those.

```bash
mboxshell export vault-export.mbox --format mbox -o handover.mbox \
  --query "from:cfo@acme.com after:2024-01-01 before:2024-06-30"
```

In the TUI, press `e` on a message to open the export popup and choose a format interactively.

### Merging mailboxes

```bash
mboxshell merge inbox.mbox archive.mbox -o all.mbox
mboxshell merge Inbox.mbox Sent.mbox -o all.mbox --source-header
```

`merge` concatenates several MBOX files into one. Duplicate messages are removed by default, so merging overlapping Takeout exports is safe. A message counts as a duplicate only when both its Message-ID and its content (everything but the `From ` envelope line) match an earlier one, so a message that merely reuses another's Message-ID cannot make it disappear; messages without a Message-ID are always kept. Pass `--no-dedup` to concatenate the inputs byte-for-byte instead (a newline is added after an input that does not end in one, so its last message does not swallow the next). The output cannot be one of the inputs.

`--source-header` injects an `X-Mbox-Source: <mailbox name>` header into every message, so the merged archive stays traceable to the mailbox each email came from. The label is the mailbox name you see: for an Apple Mail export — a directory `Inbox.mbox` holding a file literally called `mbox` — it reads `Inbox.mbox`, not `mbox`. Mailboxes that would share a label are disambiguated against each other (`Work/Inbox.mbox` vs `Personal/Inbox.mbox`).

### Extracting attachments

```bash
mboxshell attachments mail.mbox -o ./attachments/
```

Decodes and writes every attachment across the whole mailbox to the output directory. For a single message, use the `a` popup in the TUI instead.

---

## 9. Configuration file

Configuration is optional — mboxShell works out of the box. When present, the file is read from:

1. `$MBOXSHELL_CONFIG`, if set
2. Otherwise, the platform config directory:
   - Linux: `$XDG_CONFIG_HOME/mboxshell/config.toml`, or `~/.config/mboxshell/config.toml`
   - macOS: `~/Library/Application Support/mboxshell/config.toml` (not `~/.config`)
   - Windows: `%APPDATA%\mboxshell\config.toml`

`mboxshell config` shows where that is on your machine, without writing anything:

```bash
mboxshell config            # path of the config file (says so if it doesn't exist yet)
mboxshell config show       # print the file (alias: cat), with a warning for any value it ignores
mboxshell config defaults   # print the defaults as a commented file
mboxshell config defaults > "$(mboxshell config path)"   # start from the defaults
```

Every key is optional. A value mboxShell can't use (an unknown sort column, a bad `date_format`…) falls back to its default with a warning on stderr; a file that isn't valid TOML is ignored as a whole, with a warning. Keys from older versions (`[columns]`, `[performance]`, `message_text_width`, `default_format`, `default_output_dir`) never had any effect and are now ignored. This is the output of `mboxshell config defaults`:

```toml
[general]
default_sort = "date"             # date | from | subject | size
sort_order = "desc"               # desc | asc
date_format = "%Y-%m-%d %H:%M"    # strftime format for the message list
log_level = "warn"                # error | warn | info | debug | trace
# cache_dir = "/path/to/dir"      # fallback indexes and log (default: the system cache dir)

[display]
theme = "dark"                    # dark | light | terminal (NO_COLOR forces terminal)
layout = "horizontal"             # horizontal | vertical | list-only
show_sidebar = true               # label sidebar, when the mailbox has labels
max_cached_messages = 50          # decoded messages kept in memory

[export]
csv_separator = ","               # one character, e.g. ";" or "\t"
attachment_dirname = "dts"        # dts | seq-no | seq-no0
attachment_seq_width = 0          # minimum digits for seq-no names (0 = automatic)
```

- `default_sort` / `sort_order`: the list's order when a mailbox opens; the sort keys in the TUI change it as before.
- `date_format`: any [strftime](https://docs.rs/chrono/latest/chrono/format/strftime/index.html) format; the date column widens to fit it.
- `layout` / `show_sidebar`: how the TUI starts; `1`/`2`/`3` and `l` still change them.
- `csv_separator`: for `export -f csv` and the TUI's CSV export; fields containing it are quoted.

Related paths:

- **Index**: `.<mailbox>.mboxshell.idx`, next to the source file; if that folder is read-only, in the cache directory. Readable only by its owner (it holds senders and subjects).
- **Index key**: `<cache directory>/index.key`, created on first use and readable only by its owner. Deleting it (or moving the mailbox to another machine or user) just makes the indexes rebuild on the next open.
- **Cache directory**: `cache_dir`, or the OS cache dir + `/mboxshell`.
- **Log file**: `<cache directory>/mboxshell.log`.

### Themes and accessibility

`theme` picks the colours:

| Theme | For |
|-------|-----|
| `dark` (default) | Dark terminal backgrounds |
| `light` | Light backgrounds; every text colour meets WCAG AA (4.5:1) on white and on Solarized Light |
| `terminal` | No colours at all: your terminal's own foreground, background and palette, with bold, underline and reverse video for state. Best for custom palettes, high-contrast setups and monochrome terminals |

`MBOXSHELL_THEME` overrides the file, and [`NO_COLOR`](https://no-color.org) (set to anything) always selects `terminal`.

Beyond colour: the selected message is marked with `>` (marked ones with `*`), and the terminal's real cursor follows the selected row, the text being typed and the focused popup option, so screen readers, braille displays and magnifiers can track it.

---

## 10. Environment variables

| Variable | Effect |
|----------|--------|
| `MBOXSHELL_CONFIG` | Absolute path to a config file, overriding the standard location |
| `MBOXSHELL_HTML_VIEWER` | External command used by `H` to render HTML bodies. Defaults to `w3m`. Works with `chawan`, `lynx -dump`, `pandoc`, etc. The TUI suspends itself while the viewer runs and restores cleanly on exit. |
| `MBOXSHELL_LANG` | Force the interface language (`en` / `es`). Takes precedence over `LC_MESSAGES` and `LANG`. |
| `MBOXSHELL_THEME` | TUI theme (`dark` / `light` / `terminal`), overriding `theme` in the config file. |
| `NO_COLOR` | When set to a non-empty value, the TUI uses the colourless `terminal` theme. |

```bash
MBOXSHELL_HTML_VIEWER="lynx -dump" mboxshell mail.mbox
MBOXSHELL_LANG=es mboxshell mail.mbox
```

---

## 11. Language / internationalization

The interface and CLI output are available in **English** and **Spanish**. Language is resolved in this order:

1. `--lang en|es` flag
2. `MBOXSHELL_LANG`
3. `LC_MESSAGES`
4. `LANG`
5. fall back to English

```bash
mboxshell --lang es mail.mbox
```

---

## 12. Shell completions & man page

```bash
# Bash
mboxshell completions bash | sudo tee /etc/bash_completion.d/mboxshell

# Zsh (a directory on your $fpath)
mboxshell completions zsh > ~/.zfunc/_mboxshell

# Fish
mboxshell completions fish > ~/.config/fish/completions/mboxshell.fish

# PowerShell / Elvish are also supported
mboxshell completions powershell > mboxshell.ps1

# Man page
mboxshell manpage > mboxshell.1
```

---

## 13. Performance & limits

Measured on real Google Takeout exports:

| File size | Messages | First-time indexing | Re-open |
|-----------|----------|---------------------|---------|
| 500 MB | ~5 000 | ~3 s | < 1 s |
| 5 GB | ~50 000 | ~30 s | < 1 s |
| 50 GB | ~500 000 | ~5 min | < 1 s |

- RAM stays roughly flat regardless of file size — only the metadata index lives in memory.
- A single message larger than `max_message_size` (256 MB by default) is skipped to protect memory.
- List navigation is O(1) thanks to virtual scrolling.

---

## 14. Troubleshooting & FAQ

**Does mboxShell modify my mailbox?**
No. It is strictly read-only. Every export/merge writes to a new path you choose.

**The first open is slow.**
That is the one-time indexing pass. Subsequent opens read the `.mboxshell.idx` and are near-instant. Force a rebuild with `mboxshell index <file> --force` if the index ever looks stale (it is normally rebuilt automatically when the source changes).

**A body search seems to hang.**
Full-text (`body:` / bare words) scans the file on a background thread. Watch the `Searching message bodies N/M` progress in the status bar, and press `Esc` to cancel.

**`H` does nothing / errors.**
It needs an external text-mode HTML viewer. Install `w3m` (default) or set `MBOXSHELL_HTML_VIEWER` to one you have (`chawan`, `lynx -dump`, `pandoc`, …).

**Accents look wrong.**
mboxShell decodes RFC 2047 encoded-words and most charsets via `encoding_rs`. If something still looks off, view the raw source with `r` to confirm the original encoding.

**Where are logs?**
In `<cache directory>/mboxshell.log`. Increase detail with `-v` / `-vv` / `-vvv` and `log_level` in the config.

---

*See also: [README.md](../README.md) · [CHANGELOG.md](../CHANGELOG.md) · [MANUAL-ES.md](MANUAL-ES.md)*

---

## License

MIT - Copyright (c) 2026 David Carrero Fernandez-Baillo - [https://carrero.es](https://carrero.es)

Source Code: [https://github.com/dcarrero/mboxshell](https://github.com/dcarrero/mboxshell)
