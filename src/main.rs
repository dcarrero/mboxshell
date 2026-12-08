//! CLI entry point for `mboxShell`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};

use mboxshell::export::html::{HtmlOptions, InlineImages};
use mboxshell::i18n;
use mboxshell::index::{builder, reader as index_reader};

/// What happened to standard output: nothing, its reader went away, or a
/// real write error.
static STDOUT_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(STDOUT_OK);
const STDOUT_OK: u8 = 0;
const STDOUT_CLOSED: u8 = 1;
const STDOUT_FAILED: u8 = 2;

/// Write one line to standard output without panicking.
///
/// `std::println!` panics when the write fails, and the usual way for it to
/// fail is the reader leaving early: `mboxshell search … | head` ended with
/// a panic message and exit code 101. A closed pipe now just stops the
/// output; any other error (a full disk under `> file`) is reported by
/// `main` once the command is done.
fn print_line(args: std::fmt::Arguments<'_>) {
    print_text(format_args!("{args}\n"));
}

/// [`print_line`] without the line ending.
fn print_text(args: std::fmt::Arguments<'_>) {
    use std::io::Write;
    use std::sync::atomic::Ordering;

    if STDOUT_STATE.load(Ordering::Relaxed) != STDOUT_OK {
        return;
    }
    if let Err(e) = write!(std::io::stdout().lock(), "{args}") {
        let state = if e.kind() == std::io::ErrorKind::BrokenPipe {
            STDOUT_CLOSED
        } else {
            STDOUT_FAILED
        };
        STDOUT_STATE.store(state, Ordering::Relaxed);
    }
}

/// `println!` for this binary: see [`print_line`].
macro_rules! println {
    () => {
        print_line(format_args!(""))
    };
    ($($arg:tt)*) => {
        print_line(format_args!($($arg)*))
    };
}

#[derive(Parser)]
#[command(name = "mboxshell", version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// MBOX file to open
    #[arg(value_name = "FILE")]
    file: Option<PathBuf>,

    // Not `global = true`: `export` uses `-f` for `--format`, and a global
    // short would claim `-f` in every subcommand. Each subcommand that
    // indexes carries its own copy via `ForceArg` instead.
    /// Force rebuild index even if one already exists
    #[arg(short, long)]
    force: bool,

    /// Verbose logging (-v info, -vv debug, -vvv trace)
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,

    /// Language (en, es). Defaults to system locale.
    #[arg(long, value_name = "LANG")]
    lang: Option<String>,
}

/// Export formats. Parsed by clap, so a typo fails at once — before a large
/// mailbox is indexed — and `--help` lists the valid values.
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum ExportFormat {
    // One .eml file per message
    Eml,
    // One CSV row per message (metadata only)
    Csv,
    // One plain-text file per message
    #[value(alias = "text")]
    Txt,
    // One sanitized HTML file per message
    Html,
    // A single new mbox holding the selection
    Mbox,
    // A Maildir (cur/new/tmp), one file per message
    Maildir,
    // Every attachment, one folder per message, as the `attachments` command
    Attachments,
}

impl ExportFormat {
    /// The name as typed on the command line.
    fn name(self) -> &'static str {
        match self {
            Self::Eml => "eml",
            Self::Csv => "csv",
            Self::Txt => "txt",
            Self::Html => "html",
            Self::Mbox => "mbox",
            Self::Maildir => "maildir",
            Self::Attachments => "attachments",
        }
    }
}

/// Format-specific `export` switches, passed through as one value.
#[derive(Clone, Copy)]
struct ExportFlags {
    /// `--qp` (EML only).
    qp: bool,
    /// `--raw-html` (HTML only).
    raw_html: bool,
    /// `--allow-remote-images` (HTML only).
    allow_remote_images: bool,
    /// `--no-inline-images` (HTML only).
    no_inline_images: bool,
    /// `--dirname` (eml/txt/html), or the config file's when absent.
    dirname: Option<AttachmentDirname>,
    /// `--seq-width` (eml/txt/html), or the config file's when absent.
    seq_width: Option<usize>,
}

/// How `attachments` names each message's folder (issue #32).
#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum AttachmentDirname {
    // Date and subject: 20240305_090807_Invoice
    Dts,
    // Position in the mailbox, the first message being 1
    #[value(name = "seq-no")]
    SeqNo,
    // Position in the mailbox, the first message being 0
    #[value(name = "seq-no0")]
    SeqNo0,
}

/// Shared `-f/--force` flag for the subcommands that build an index.
#[derive(clap::Args, Clone, Copy)]
struct ForceArg {
    /// Force rebuild index even if one already exists
    #[arg(short, long)]
    force: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Open a file in the TUI
    Open {
        /// MBOX file
        path: PathBuf,
        #[command(flatten)]
        force: ForceArg,
    },
    /// Index an MBOX file
    Index {
        /// MBOX file
        path: PathBuf,
        #[command(flatten)]
        force: ForceArg,
    },
    /// Show statistics
    Stats {
        /// MBOX file
        path: PathBuf,
        /// Print JSON instead of a table
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        force: ForceArg,
    },
    /// Search messages
    Search {
        /// MBOX file
        path: PathBuf,
        /// Search query, e.g. "from:alice after:2024-01-01"
        query: String,
        /// Print JSON instead of a table
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        force: ForceArg,
    },
    /// Export messages
    Export {
        /// MBOX file
        path: PathBuf,
        /// Output format. `mbox` writes the selection (see --query) to a
        /// single new mailbox file; `maildir` writes it into a Maildir;
        /// `attachments` extracts the attachments as the `attachments`
        /// command does. Several formats can be done in one pass, repeated
        /// (`-f html -f csv`) or comma-separated (`-f html,csv,attachments`).
        #[arg(short, long = "format", value_enum, value_delimiter = ',', default_values_t = [ExportFormat::Eml])]
        format: Vec<ExportFormat>,
        /// Destination. A folder for eml/txt/html/maildir/attachments; a
        /// file for csv and mbox (a folder gets `export.csv` /
        /// `export.mbox` inside it). With several formats, always a folder.
        #[arg(short, long)]
        output: PathBuf,
        /// Only export the messages matching this search query
        #[arg(long, allow_hyphen_values = true)]
        query: Option<String>,
        /// Re-encode 8-bit text bodies as quoted-printable so the EML is
        /// pure 7-bit ASCII. Helps strict-UTF-8 tools (eml-extractor,
        /// emlAnalyzer). Only affects --format=eml.
        #[arg(long)]
        qp: bool,
        /// Keep the original HTML body unsanitized (scripts, on* handlers,
        /// iframes preserved). Only safe for local archival — DO NOT serve
        /// these files. Only affects --format=html.
        #[arg(long)]
        raw_html: bool,
        /// Keep remote images in HTML exports. They are blocked by default:
        /// opening the file would fetch them, and tracking pixels report
        /// when and from where the message was read. Only affects
        /// --format=html.
        #[arg(long)]
        allow_remote_images: bool,
        /// Leave out the images the message shows inline (`cid:`). By
        /// default they are embedded in the page as `data:` URIs, after
        /// checking they are PNG, JPEG, GIF or WebP; they come from the
        /// message itself, so nothing is fetched. Only affects --format=html.
        #[arg(long)]
        no_inline_images: bool,
        /// Name eml/txt/html files like the `attachments` folders: dts
        /// (date and subject, the default) keeps the usual names, seq-no or
        /// seq-no0 name each file after its message's number (`0007.html`
        /// for folder `0007/`). txt and html also list that folder under
        /// the attachments; csv adds a last column, File, with that name
        /// (`0007`, no extension).
        #[arg(long, value_enum)]
        dirname: Option<AttachmentDirname>,
        /// Minimum digits of a seq-no/seq-no0 name, as in `attachments`
        #[arg(long, value_name = "N", value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(0..=mboxshell::export::attachment::MAX_SEQ_WIDTH as u64))]
        seq_width: Option<usize>,
        /// Force rebuild index even if one already exists
        #[arg(long)]
        force: bool,
    },
    /// Merge multiple MBOX files
    Merge {
        /// MBOX files to merge (two or more)
        #[arg(required = true, num_args = 2..)]
        inputs: Vec<PathBuf>,
        /// Merged mailbox to write
        #[arg(short, long)]
        output: PathBuf,
        /// Skip duplicate detection (same Message-ID and same content) and
        /// concatenate the inputs byte-for-byte (preserves original bytes and
        /// line endings; only a missing final newline is added between inputs).
        #[arg(long)]
        no_dedup: bool,
        /// Inject an `X-Mbox-Source: <mailbox name>` header into every message
        /// so the merged archive stays traceable to its source mailbox. The
        /// name is the one you see (`Inbox.mbox`, not Apple Mail's inner
        /// `mbox` file).
        #[arg(long)]
        source_header: bool,
    },
    /// Extract all attachments
    Attachments {
        /// MBOX file
        path: PathBuf,
        /// Folder to extract the attachments into
        #[arg(short, long)]
        output: PathBuf,
        /// How to name each message's folder: dts (date and subject, the
        /// default), seq-no (position in the mailbox from 1) or seq-no0
        /// (from 0)
        #[arg(long, value_enum)]
        dirname: Option<AttachmentDirname>,
        /// Minimum digits of a seq-no/seq-no0 folder, zero-padded (default:
        /// enough for the mailbox's message count)
        #[arg(long, value_name = "N", value_parser = clap::builder::RangedU64ValueParser::<usize>::new().range(0..=mboxshell::export::attachment::MAX_SEQ_WIDTH as u64))]
        seq_width: Option<usize>,
        #[command(flatten)]
        force: ForceArg,
    },
    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// Generate a man page
    Manpage,
    /// Show the config file: where it is, its contents or the defaults
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },
}

/// What `mboxshell config` prints. Everything goes to stdout; nothing is
/// written to disk.
#[derive(Subcommand, Clone, Copy)]
enum ConfigAction {
    /// Print the path of the config file, whether or not it exists (default)
    Path,
    /// Print the config file, or fail if there is none
    #[command(alias = "cat")]
    Show,
    /// Print the built-in defaults as a commented config file
    Defaults,
}

/// Detect language early from --lang arg or system env, before clap processes --help.
fn detect_lang_early() -> i18n::Lang {
    // Check --lang flag in raw args. `args_os`, not `args`: the latter
    // panics on an argument that is not UTF-8, such as a mailbox named in
    // Latin-1 on Linux, before clap ever sees it. Such an argument is never
    // `--lang`, so it reads as an empty string here.
    let args: Vec<String> = std::env::args_os()
        .map(|a| a.to_str().unwrap_or_default().to_string())
        .collect();
    for i in 0..args.len() {
        if args[i] == "--lang" {
            if let Some(code) = args.get(i + 1) {
                if let Some(lang) = i18n::Lang::from_code(code) {
                    return lang;
                }
            }
        }
        if let Some(code) = args[i].strip_prefix("--lang=") {
            if let Some(lang) = i18n::Lang::from_code(code) {
                return lang;
            }
        }
    }
    i18n::detect_system_lang()
}

/// Build a localized clap Command using i18n strings.
fn build_localized_command() -> clap::Command {
    let mut cmd = Cli::command();
    cmd = cmd
        .about(i18n::app_about())
        .long_about(i18n::app_long_about())
        .after_help(i18n::app_after_help());

    // Localize subcommands
    let subcommands: Vec<clap::Command> = cmd
        .get_subcommands()
        .map(|sub| {
            let mut s = sub.clone();
            match s.get_name() {
                "open" => {
                    s = s.about(i18n::help_cmd_open());
                }
                "index" => {
                    s = s.about(i18n::help_cmd_index());
                }
                "stats" => {
                    s = s.about(i18n::help_cmd_stats());
                }
                "search" => {
                    s = s
                        .about(i18n::help_cmd_search())
                        .after_help(i18n::search_syntax_text());
                }
                "export" => {
                    s = s
                        .about(i18n::help_cmd_export())
                        .after_help(i18n::search_syntax_text());
                }
                "merge" => {
                    s = s.about(i18n::help_cmd_merge());
                }
                "attachments" => {
                    s = s.about(i18n::help_cmd_attachments());
                }
                "completions" => {
                    s = s.about(i18n::help_cmd_completions());
                }
                "manpage" => {
                    s = s.about(i18n::help_cmd_manpage());
                }
                "config" => {
                    s = s
                        .about(i18n::help_cmd_config())
                        .mut_subcommand("path", |c| c.about(i18n::help_cmd_config_path()))
                        .mut_subcommand("show", |c| c.about(i18n::help_cmd_config_show()))
                        .mut_subcommand("defaults", |c| c.about(i18n::help_cmd_config_defaults()));
                }
                _ => {}
            }
            s
        })
        .collect();

    // Replace subcommands (clear and re-add)
    for sub in subcommands {
        cmd = cmd.mut_subcommand(sub.get_name(), |_| sub.clone());
    }

    if i18n::lang() == i18n::Lang::Es {
        cmd = spanish_help(cmd);
    }
    cmd
}

/// Spanish help text for each argument, keyed by (subcommand, argument id);
/// `""` is the top-level command. The English text lives in the doc comments.
const ARG_HELP_ES: &[(&str, &str, &str)] = &[
    ("", "file", "Fichero MBOX que abrir"),
    ("", "force", "Reconstruir el índice aunque ya exista"),
    ("", "verbose", "Registro detallado (-v info, -vv debug, -vvv trace)"),
    ("", "lang", "Idioma (en, es). Por defecto, el del sistema"),
    ("*", "path", "Fichero MBOX"),
    ("*", "force", "Reconstruir el índice aunque ya exista"),
    ("*", "json", "Mostrar JSON en vez de una tabla"),
    ("search", "query", "Consulta, p. ej. \"from:ana after:2024-01-01\""),
    ("export", "query", "Exportar solo los mensajes que cumplan esta consulta"),
    (
        "export",
        "format",
        "Formato de salida. `mbox` escribe la selección (ver --query) en un buzón nuevo; `maildir`, en un Maildir; `attachments` extrae los adjuntos como el comando `attachments`. Se pueden hacer varios en una pasada, repitiendo la opción (`-f html -f csv`) o separándolos con comas (`-f html,csv,attachments`)",
    ),
    (
        "export",
        "output",
        "Destino. Una carpeta para eml/txt/html/maildir/attachments; un fichero para csv y mbox (en una carpeta se escribe `export.csv` / `export.mbox` dentro). Con varios formatos, siempre una carpeta",
    ),
    (
        "export",
        "qp",
        "Recodificar los cuerpos de 8 bits como quoted-printable para que el EML sea ASCII de 7 bits. Solo afecta a --format=eml",
    ),
    (
        "export",
        "raw_html",
        "Mantener el HTML original sin sanear (scripts, on*, iframes). Solo para archivado local: NO sirvas estos ficheros. Solo afecta a --format=html",
    ),
    (
        "export",
        "allow_remote_images",
        "Conservar las imágenes remotas en los exports HTML. Por defecto se bloquean: abrir el fichero las descargaría y los píxeles de rastreo delatan cuándo y desde dónde se leyó el mensaje. Solo afecta a --format=html",
    ),
    (
        "export",
        "no_inline_images",
        "Dejar fuera las imágenes que el mensaje muestra integradas (`cid:`). Por defecto se incrustan en la página como URI `data:`, tras comprobar que son PNG, JPEG, GIF o WebP; vienen del propio mensaje, así que no se descarga nada. Solo afecta a --format=html",
    ),
    (
        "export",
        "dirname",
        "Nombrar los ficheros eml/txt/html como las carpetas de `attachments`: dts (fecha y asunto, por defecto) deja los nombres de siempre; seq-no o seq-no0 nombran cada fichero con el número de su mensaje (`0007.html` para la carpeta `0007/`). En txt y html, además, la lista de adjuntos indica esa carpeta; en csv, una última columna, File, lleva ese nombre (`0007`, sin extensión)",
    ),
    (
        "export",
        "seq_width",
        "Dígitos mínimos de un nombre seq-no/seq-no0, como en `attachments`",
    ),
    ("merge", "inputs", "Ficheros MBOX que combinar (dos o más)"),
    ("merge", "output", "Buzón combinado que escribir"),
    (
        "merge",
        "no_dedup",
        "No buscar Message-ID duplicados y concatenar las entradas byte a byte",
    ),
    (
        "merge",
        "source_header",
        "Añadir a cada mensaje una cabecera `X-Mbox-Source: <buzón>` para saber de qué buzón viene",
    ),
    ("attachments", "output", "Carpeta donde extraer los adjuntos"),
    (
        "attachments",
        "dirname",
        "Cómo nombrar la carpeta de cada mensaje: dts (fecha y asunto, por defecto), seq-no (posición en el buzón desde 1) o seq-no0 (desde 0)",
    ),
    (
        "attachments",
        "seq_width",
        "Dígitos mínimos de una carpeta seq-no/seq-no0, rellenando con ceros (por defecto: los que pida el número de mensajes del buzón)",
    ),
    ("completions", "shell", "Shell para la que generar el autocompletado"),
];

/// Translate the generated help to Spanish: argument help, the built-in
/// `-h`/`-V` flags and the section headings clap would print in English.
fn spanish_help(cmd: clap::Command) -> clap::Command {
    fn localize(cmd: clap::Command, name: &str) -> clap::Command {
        let cmd = cmd
            .help_template(
                "{before-help}{about-with-newline}\nUso: {usage}\n\n{all-args}{after-help}",
            )
            .subcommand_help_heading("Comandos")
            .disable_help_flag(true)
            .arg(
                clap::Arg::new("help")
                    .short('h')
                    .long("help")
                    .action(clap::ArgAction::Help)
                    .help("Mostrar la ayuda"),
            );
        cmd.mut_args(|arg| {
            let id = arg.get_id().as_str().to_string();
            let text = ARG_HELP_ES
                .iter()
                .find(|(sub, a, _)| *a == id && *sub == name)
                .or_else(|| {
                    ARG_HELP_ES
                        .iter()
                        .find(|(sub, a, _)| *a == id && *sub == "*" && !name.is_empty())
                })
                .map(|(_, _, t)| *t);
            let arg = match text {
                Some(t) => arg.help(t).long_help(None),
                None => arg,
            };
            let heading = if arg.is_positional() {
                "Argumentos"
            } else {
                "Opciones"
            };
            arg.help_heading(heading)
        })
    }

    let mut cmd = localize(cmd, "").disable_version_flag(true).arg(
        clap::Arg::new("version")
            .short('V')
            .long("version")
            .action(clap::ArgAction::Version)
            .help("Mostrar la versión")
            .help_heading("Opciones"),
    );
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|s| s.get_name().to_string())
        .collect();
    for name in names {
        cmd = cmd.mut_subcommand(&name, |s| localize(s, &name));
    }
    cmd
}

fn main() -> anyhow::Result<()> {
    let result = run();
    if result.is_ok() && STDOUT_STATE.load(std::sync::atomic::Ordering::Relaxed) == STDOUT_FAILED {
        anyhow::bail!("{}", i18n::err_writing_output());
    }
    result
}

/// Parse the command line and run the command.
fn run() -> anyhow::Result<()> {
    // Detect language BEFORE clap parsing so --help is localized
    let lang = detect_lang_early();
    i18n::set_lang(lang);

    // Build localized command and parse
    let cmd = build_localized_command();
    let matches = cmd.get_matches();
    let cli = Cli::from_arg_matches(&matches)?;

    // Load configuration
    let (config, config_warnings) = mboxshell::config::load_config();
    mboxshell::config::set_active(config.clone());

    // Configure logging: stderr + optional log file
    let log_level = match cli.verbose {
        0 => config.general.log_level.as_str(),
        1 => "info",
        2 => "debug",
        _ => "trace",
    };
    setup_logging(log_level, &config);
    // `config show` reports the same problems itself, next to the file.
    if !matches!(cli.command, Some(Commands::Config { .. })) {
        for warning in &config_warnings {
            tracing::warn!("{warning}");
        }
    }

    // The one display setting the TUI reads today; `NO_COLOR` and
    // `MBOXSHELL_THEME` can override it (see `tui::theme`).
    mboxshell::tui::theme::set_theme(mboxshell::tui::theme::ThemeKind::resolve(
        &config.display.theme,
    ));

    // `-f` before the subcommand (`mboxshell -f index x.mbox`) and after it
    // (`mboxshell index x.mbox -f`) both mean the same thing.
    let root_force = cli.force;

    match cli.command {
        Some(Commands::Index { path, force }) => cmd_index(&path, root_force || force.force),
        Some(Commands::Stats { path, json, force }) => {
            cmd_stats(&path, json, root_force || force.force)
        }
        Some(Commands::Open { path, force }) => cmd_open(&path, root_force || force.force),
        None => {
            if let Some(path) = cli.file {
                cmd_open(&path, root_force)
            } else {
                cmd_open_interactive()
            }
        }
        Some(Commands::Search {
            path,
            query,
            json,
            force,
        }) => cmd_search(&path, &query, json, root_force || force.force),
        Some(Commands::Export {
            path,
            format,
            output,
            query,
            qp,
            raw_html,
            allow_remote_images,
            no_inline_images,
            dirname,
            seq_width,
            force,
        }) => cmd_export(
            &path,
            &format,
            &output,
            query.as_deref(),
            root_force || force,
            ExportFlags {
                qp,
                raw_html,
                allow_remote_images,
                no_inline_images,
                dirname,
                seq_width,
            },
            &config.export,
        ),
        Some(Commands::Merge {
            inputs,
            output,
            no_dedup,
            source_header,
        }) => cmd_merge(&inputs, &output, !no_dedup, source_header),
        Some(Commands::Attachments {
            path,
            output,
            dirname,
            seq_width,
            force,
        }) => cmd_attachments(
            &path,
            &output,
            dirname,
            seq_width,
            &config.export,
            root_force || force.force,
        ),
        Some(Commands::Completions { shell }) => cmd_completions(shell),
        Some(Commands::Manpage) => cmd_manpage(),
        Some(Commands::Config { action }) => cmd_config(action.unwrap_or(ConfigAction::Path)),
    }
}

/// Size past which the log is moved aside to `mboxshell.log.old` at startup.
const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;

/// Keep the log file bounded and private before the appender opens it.
///
/// The appender never rotates, so a log past [`LOG_ROTATE_BYTES`] replaces
/// `mboxshell.log.old` (one generation kept). The file is then created owner
/// only (0600 on Unix): it names the mailboxes the user opens. Best-effort —
/// any error just leaves logging as it was.
fn prepare_log_file(path: &std::path::Path) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > LOG_ROTATE_BYTES) {
        let _ = std::fs::rename(path, path.with_extension("log.old"));
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        options.mode(0o600);
        // `mode` only applies to a newly created file; tighten an older one.
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    let _ = options.open(path);
}

/// Set up tracing with stderr output and optional file logging.
fn setup_logging(level: &str, config: &mboxshell::config::Config) {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;

    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(level));

    // Colour only when a person is reading stderr: redirected to a file or a
    // pipe, the escape codes are just noise. While the TUI owns the screen,
    // stderr output would be drawn over it, so it goes to the log file only.
    use std::io::IsTerminal;
    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_ansi(std::io::stderr().is_terminal())
        .with_writer(|| -> Box<dyn std::io::Write> {
            if mboxshell::tui::TUI_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
                Box::new(std::io::sink())
            } else {
                Box::new(std::io::stderr())
            }
        });

    // Try to set up file logging
    let log_dir = mboxshell::config::cache_dir(config);
    if std::fs::create_dir_all(&log_dir).is_ok() {
        prepare_log_file(&log_dir.join("mboxshell.log"));
        let file_appender = tracing_appender::rolling::never(&log_dir, "mboxshell.log");
        let file_layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(file_appender);

        tracing_subscriber::registry()
            .with(env_filter)
            .with(stderr_layer)
            .with(file_layer)
            .init();
    } else {
        // Fall back to stderr only
        tracing_subscriber::registry()
            .with(env_filter)
            .with(stderr_layer)
            .init();
    }
}

/// `mboxshell config`: print the config file's path, its contents or the
/// built-in defaults. Read-only; everything goes to stdout.
fn cmd_config(action: ConfigAction) -> anyhow::Result<()> {
    let path = mboxshell::config::config_file_path();
    match action {
        ConfigAction::Path => {
            let path = path.ok_or_else(|| anyhow::anyhow!(i18n::msg_config_no_path()))?;
            println!("{}", path.display());
            if !path.exists() {
                eprintln!("{}", i18n::msg_config_not_created());
            }
        }
        ConfigAction::Show => {
            let path = path.ok_or_else(|| anyhow::anyhow!(i18n::msg_config_no_path()))?;
            let contents = std::fs::read_to_string(&path).map_err(|e| {
                anyhow::anyhow!("{} {}: {e}", i18n::msg_config_cannot_read(), path.display())
            })?;
            print_text(format_args!("{contents}"));
            // Say so if mboxshell would ignore the file, since `show` is
            // where people look when a setting seems to have no effect.
            match toml::from_str::<mboxshell::config::Config>(&contents) {
                Ok(cfg) => {
                    for warning in cfg.sanitized().1 {
                        eprintln!("{warning}");
                    }
                }
                Err(e) => eprintln!("{}\n{e}", i18n::msg_config_parse_error()),
            }
        }
        ConfigAction::Defaults => {
            print_text(format_args!("{}", mboxshell::config::defaults_toml()));
        }
    }
    Ok(())
}

/// Generate shell completions and print to stdout.
fn cmd_completions(shell: clap_complete::Shell) -> anyhow::Result<()> {
    let mut cmd = Cli::command();
    clap_complete::generate(shell, &mut cmd, "mboxshell", &mut std::io::stdout());
    Ok(())
}

/// Generate a man page and print to stdout.
fn cmd_manpage() -> anyhow::Result<()> {
    let cmd = Cli::command();
    let man = clap_mangen::Man::new(cmd);
    let mut buf = Vec::new();
    man.render(&mut buf)?;
    std::io::Write::write_all(&mut std::io::stdout(), &buf)?;
    Ok(())
}

/// Index an MBOX file and print statistics.
fn cmd_index(path: &Path, force: bool) -> anyhow::Result<()> {
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }

    let file_size = std::fs::metadata(path)?.len();
    let pb = ProgressBar::new(file_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{bytes}}/{{total_bytes}} ({{eta}})",
                i18n::msg_indexing()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    let start = Instant::now();

    let entries = builder::build_index(
        path,
        force,
        Some(&|current, total| {
            pb.set_length(total);
            pb.set_position(current);
        }),
    )?;

    pb.finish_and_clear();

    let elapsed = start.elapsed();
    let idx_size = builder::index_file_size(path);

    print_stats_table(path, file_size, &entries, elapsed, idx_size);

    Ok(())
}

/// Show statistics for an MBOX file.
fn cmd_stats(path: &Path, json: bool, force: bool) -> anyhow::Result<()> {
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }

    let file_size = std::fs::metadata(path)?.len();

    let pb = ProgressBar::new(file_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{bytes}}/{{total_bytes}}",
                i18n::msg_building_index()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    let start = Instant::now();
    let entries = builder::build_index(
        path,
        force,
        Some(&|current, total| {
            pb.set_length(total);
            pb.set_position(current);
        }),
    )?;
    pb.finish_and_clear();
    let elapsed = start.elapsed();
    let idx_size = builder::index_file_size(path);

    if json {
        print_stats_json(path, file_size, &entries, elapsed, idx_size)?;
    } else {
        print_stats_table(path, file_size, &entries, elapsed, idx_size);
    }

    Ok(())
}

fn cmd_open(path: &Path, force: bool) -> anyhow::Result<()> {
    // The TUI draws with cursor movement and an alternate screen: into a pipe,
    // a file or a `TERM=dumb` console that is only garbage. Say so, and point
    // at the commands that do work there.
    use std::io::IsTerminal;
    let dumb = std::env::var("TERM").is_ok_and(|t| t == "dumb");
    if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() || dumb {
        anyhow::bail!("{}", i18n::err_tui_needs_terminal());
    }
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }
    mboxshell::tui::run_tui(path.to_path_buf(), force)
}

fn cmd_open_interactive() -> anyhow::Result<()> {
    eprintln!("{}", i18n::err_no_file_given());
    // A usage error, like clap's own: scripts must not read it as success.
    std::process::exit(2);
}

/// Search messages in an MBOX file and print results.
fn cmd_search(path: &Path, query: &str, json: bool, force: bool) -> anyhow::Result<()> {
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }

    // Build/load index
    let entries = builder::build_index(path, force, None)?;

    let pb = ProgressBar::new(entries.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{pos}}/{{len}}",
                i18n::cli_searching()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    let (_parsed_query, results) = mboxshell::search::execute(
        path,
        &entries,
        query,
        Some(&|current, total| {
            pb.set_length(total as u64);
            pb.set_position(current as u64);
            true
        }),
    )?;

    pb.finish_and_clear();

    if json {
        print_search_results_json(&entries, &results)?;
    } else {
        print_search_results_table(&entries, &results);
    }

    Ok(())
}

/// Export messages from an MBOX file.
///
/// `formats` may name several formats (issue #61): the mailbox is indexed,
/// opened and searched once, and each format is written in turn into the
/// same `output` folder.
fn cmd_export(
    path: &Path,
    formats: &[ExportFormat],
    output: &Path,
    query: Option<&str>,
    force: bool,
    flags: ExportFlags,
    export_config: &mboxshell::config::ExportConfig,
) -> anyhow::Result<()> {
    let mut unique: Vec<ExportFormat> = Vec::with_capacity(formats.len());
    for &f in formats {
        if !unique.contains(&f) {
            unique.push(f);
        }
    }
    let several = unique.len() > 1;
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }

    // Resolve the configured name before indexing, so a typo costs nothing.
    let dirname = resolve_dirname(flags.dirname, export_config)?;
    if several && output.is_file() {
        anyhow::bail!(
            "{}: {}",
            i18n::err_export_output_not_folder(),
            output.display()
        );
    }

    let entries = builder::build_index(path, force, None)?;
    // Numbered over the whole mailbox even with --query, so the names
    // match the folders `attachments` creates (issue #39).
    let naming = folder_naming(dirname, flags.seq_width, export_config, entries.len());
    let mut store = mboxshell::store::reader::MboxStore::open(path)?;

    // Filter by query if provided
    let indices: Vec<usize> = if let Some(q) = query {
        let (_, results) = mboxshell::search::execute(path, &entries, q, None)?;
        results
    } else {
        (0..entries.len()).collect()
    };

    let selected: Vec<&mboxshell::model::mail::MailEntry> =
        indices.iter().map(|&i| &entries[i]).collect();

    let mut failed_attachments = 0usize;
    for format in unique {
        failed_attachments += export_format(
            format, several, path, output, &mut store, &selected, naming, flags,
        )?;
    }
    if failed_attachments > 0 {
        anyhow::bail!("{} {}", failed_attachments, i18n::cli_attachments_failed());
    }

    Ok(())
}

/// Write one export format for the selected messages.
///
/// `several` is true when other formats share the same `output`, which is
/// then always a folder. Returns the number of attachments that could not be
/// written (only `attachments` has any), so the caller fails at the end
/// instead of leaving the other formats undone.
#[allow(clippy::too_many_arguments)]
fn export_format(
    format: ExportFormat,
    several: bool,
    path: &Path,
    output: &Path,
    store: &mut mboxshell::store::reader::MboxStore,
    selected: &[&mboxshell::model::mail::MailEntry],
    naming: mboxshell::export::attachment::FolderNaming,
    flags: ExportFlags,
) -> anyhow::Result<usize> {
    let ExportFlags {
        qp,
        raw_html,
        allow_remote_images,
        no_inline_images,
        ..
    } = flags;
    // With several formats the destination is a folder, whatever its name.
    let as_file = !several && output.extension().is_some();

    println!(
        "  {} {} {} ({}) \u{2192} {}",
        i18n::cli_export_count(),
        selected.len(),
        i18n::cli_mbox_messages(),
        format.name(),
        output.display()
    );

    let pb = ProgressBar::new(selected.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{pos}}/{{len}}",
                i18n::cli_exporting()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    match format {
        ExportFormat::Eml => {
            std::fs::create_dir_all(output)?;
            let paths = mboxshell::export::eml::export_multiple_eml_opts(
                store,
                selected,
                output,
                qp,
                Some(naming),
                &|current, _total| {
                    pb.set_position(current as u64);
                },
            )?;
            pb.finish_and_clear();
            println!(
                "  {} {} {}",
                i18n::cli_exported_eml(),
                paths.len(),
                i18n::cli_eml_files()
            );
        }
        ExportFormat::Csv => {
            let csv_path = if as_file {
                output.to_path_buf()
            } else {
                output.join("export.csv")
            };
            if mboxshell::fsutil::same_file(&csv_path, path) {
                anyhow::bail!("{}: {}", i18n::err_output_is_input(), csv_path.display());
            }
            if let Some(parent) = csv_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            mboxshell::export::csv::export_csv_named(selected, &csv_path, Some(naming))?;
            pb.finish_and_clear();
            println!("  {} {}", i18n::cli_exported_csv(), csv_path.display());
        }
        ExportFormat::Txt => {
            std::fs::create_dir_all(output)?;
            let mut count = 0usize;
            for (i, entry) in selected.iter().enumerate() {
                pb.set_position(i as u64);
                let body = store.get_message(entry)?;
                mboxshell::export::text::export_text_opts(entry, &body, output, Some(naming))?;
                count += 1;
            }
            pb.finish_and_clear();
            println!(
                "  {} {} {}",
                i18n::cli_exported_txt(),
                count,
                i18n::cli_txt_files()
            );
        }
        ExportFormat::Html => {
            std::fs::create_dir_all(output)?;
            let mut count = 0usize;
            for (i, entry) in selected.iter().enumerate() {
                pb.set_position(i as u64);
                let body = store.get_message(entry)?;
                // Raw mode keeps the markup exactly as it was, `cid:` included.
                let inline_images = if raw_html || no_inline_images {
                    InlineImages::default()
                } else {
                    InlineImages::load(store, entry, &body)?
                };
                mboxshell::export::html::export_html_with(
                    entry,
                    &body,
                    output,
                    &HtmlOptions {
                        raw: raw_html,
                        allow_remote_images,
                        inline_images,
                        naming: Some(naming),
                    },
                )?;
                count += 1;
            }
            pb.finish_and_clear();
            println!(
                "  {} {} {}",
                i18n::cli_exported_html(),
                count,
                i18n::cli_html_files()
            );
        }
        ExportFormat::Mbox => {
            // One new mailbox holding just the selection — the handover flow.
            // Like CSV this writes a file, not a folder of files.
            let mbox_path = if as_file {
                output.to_path_buf()
            } else {
                output.join("export.mbox")
            };
            if let Some(parent) = mbox_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let count = mboxshell::export::mbox::export_mbox(
                store,
                selected,
                &mbox_path,
                &|current, _total| {
                    pb.set_position(current as u64);
                },
            )?;
            pb.finish_and_clear();
            println!(
                "  {} {} ({} {})",
                i18n::cli_exported_mbox(),
                mbox_path.display(),
                count,
                i18n::cli_mbox_messages()
            );
        }
        ExportFormat::Maildir => {
            let count = mboxshell::export::maildir::export_maildir(
                store,
                selected,
                output,
                &|current, _total| {
                    pb.set_position(current as u64);
                },
            )?;
            pb.finish_and_clear();
            println!(
                "  {} {} ({} {})",
                i18n::cli_exported_maildir(),
                output.display(),
                count,
                i18n::cli_mbox_messages()
            );
        }
        ExportFormat::Attachments => {
            let report = mboxshell::export::attachment::export_bulk_attachments(
                store,
                selected,
                output,
                naming,
                &|current, _total| {
                    pb.set_position(current as u64);
                },
            )?;
            pb.finish_and_clear();
            if report.paths.is_empty() && report.failed == 0 {
                println!("  {}", i18n::cli_no_attachments_found());
            } else {
                println!(
                    "  {} {} {} {}",
                    i18n::cli_extracted(),
                    report.paths.len(),
                    i18n::cli_attachments_to(),
                    output.display()
                );
            }
            return Ok(report.failed);
        }
    }

    Ok(0)
}

/// Merge multiple MBOX files into one.
fn cmd_merge(
    inputs: &[PathBuf],
    output: &Path,
    dedup: bool,
    add_source_header: bool,
) -> anyhow::Result<()> {
    for input in inputs {
        if !input.exists() {
            anyhow::bail!("{}: {}", i18n::err_file_not_found(), input.display());
        }
    }

    let pb = ProgressBar::new(inputs.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{pos}}/{{len}} files",
                i18n::cli_merging()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    let stats = mboxshell::export::mbox::merge_mbox_files(
        inputs,
        output,
        dedup,
        add_source_header,
        &|current, _total, _name| {
            pb.set_position(current as u64);
        },
    )?;

    pb.finish_and_clear();

    use humansize::{format_size, BINARY};
    println!();
    println!("  {}", i18n::cli_merge_complete());
    println!("  {:<25} {}", i18n::cli_input_files(), stats.input_files);
    println!(
        "  {:<25} {}",
        i18n::cli_total_messages(),
        stats.total_messages
    );
    if dedup {
        println!(
            "  {:<25} {}",
            i18n::cli_duplicates_removed(),
            stats.duplicates_removed
        );
    }
    if add_source_header {
        println!(
            "  {:<25} {}",
            i18n::cli_tagged_with_source(),
            stats.source_header_added
        );
    }
    println!(
        "  {:<25} {}",
        i18n::cli_output_size(),
        format_size(stats.output_size, BINARY)
    );
    println!("  {:<25} {}", i18n::cli_output_file(), output.display());
    println!();

    Ok(())
}

/// The `--dirname` given, or else the config file's `attachment_dirname`.
fn resolve_dirname(
    dirname: Option<AttachmentDirname>,
    export_config: &mboxshell::config::ExportConfig,
) -> anyhow::Result<AttachmentDirname> {
    use clap::ValueEnum;

    match dirname {
        Some(d) => Ok(d),
        None => {
            AttachmentDirname::from_str(&export_config.attachment_dirname, true).map_err(|_| {
                anyhow::anyhow!(
                    "attachment_dirname = \"{}\": dts | seq-no | seq-no0",
                    export_config.attachment_dirname
                )
            })
        }
    }
}

/// How `attachments` names its folders, and `export` its files, for a
/// mailbox of `total` messages. Both commands go through here so their
/// names always match (issue #39).
fn folder_naming(
    dirname: AttachmentDirname,
    seq_width: Option<usize>,
    export_config: &mboxshell::config::ExportConfig,
    total: usize,
) -> mboxshell::export::attachment::FolderNaming {
    use mboxshell::export::attachment::FolderNaming;

    match dirname {
        AttachmentDirname::Dts => FolderNaming::DateSubject,
        AttachmentDirname::SeqNo | AttachmentDirname::SeqNo0 => FolderNaming::sequence(
            u64::from(dirname == AttachmentDirname::SeqNo),
            seq_width.unwrap_or(export_config.attachment_seq_width),
            total,
        ),
    }
}

/// Extract all attachments from an MBOX file.
///
/// `dirname` and `seq_width` come from the command line and win over the
/// `[export]` settings of the config file.
fn cmd_attachments(
    path: &Path,
    output: &Path,
    dirname: Option<AttachmentDirname>,
    seq_width: Option<usize>,
    export_config: &mboxshell::config::ExportConfig,
    force: bool,
) -> anyhow::Result<()> {
    if !path.exists() {
        anyhow::bail!("{}: {}", i18n::err_file_not_found(), path.display());
    }

    // Resolve the configured name before indexing, so a typo costs nothing.
    let dirname = resolve_dirname(dirname, export_config)?;

    let entries = builder::build_index(path, force, None)?;
    let naming = folder_naming(dirname, seq_width, export_config, entries.len());
    let mut store = mboxshell::store::reader::MboxStore::open(path)?;

    // Every message is looked at, not only those the index flags: the flag
    // comes from a fast scan while indexing, and what counts is what the
    // MIME parser finds. Trusting the flag silently skipped attachments.
    let all: Vec<&mboxshell::model::mail::MailEntry> = entries.iter().collect();

    println!("  {} {} message(s)", i18n::cli_extracting_from(), all.len());

    let pb = ProgressBar::new(all.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(&format!(
                "{{spinner:.green}} {} [{{bar:40.cyan/blue}}] {{pos}}/{{len}}",
                i18n::cli_extracting()
            ))
            .expect("valid template")
            .progress_chars("#>-"),
    );

    let report = mboxshell::export::attachment::export_bulk_attachments(
        &mut store,
        &all,
        output,
        naming,
        &|current, _total| {
            pb.set_position(current as u64);
        },
    )?;

    pb.finish_and_clear();
    if report.paths.is_empty() && report.failed == 0 {
        println!("  {}", i18n::cli_no_attachments_found());
        return Ok(());
    }
    println!(
        "  {} {} {} {}",
        i18n::cli_extracted(),
        report.paths.len(),
        i18n::cli_attachments_to(),
        output.display()
    );
    if report.failed > 0 {
        anyhow::bail!("{} {}", report.failed, i18n::cli_attachments_failed());
    }

    Ok(())
}

/// Print search results as a human-readable table.
fn print_search_results_table(entries: &[mboxshell::model::mail::MailEntry], results: &[usize]) {
    use humansize::{format_size, BINARY};

    println!();
    println!("  {} {}", results.len(), i18n::tui_results());
    println!();

    if results.is_empty() {
        return;
    }

    println!(
        "  {:<4} {:<17} {:<25} {:<40} {:>8}",
        "#",
        i18n::tui_col_date(),
        i18n::tui_col_from(),
        i18n::tui_col_subject(),
        i18n::tui_col_size()
    );
    println!("  {}", "-".repeat(98));

    for (i, &idx) in results.iter().enumerate() {
        let entry = &entries[idx];
        let date = entry.local_date().format("%Y-%m-%d %H:%M").to_string();
        let from = if entry.from.display_name.is_empty() {
            &entry.from.address
        } else {
            &entry.from.display_name
        };
        // Sanitize before printing: raw header fields can carry ESC/OSC
        // sequences (RFC 2047 encoded-words decode into real control bytes),
        // which would be terminal-injection when written straight to stdout.
        let from_trunc =
            mboxshell::tui::text::sanitize_line(&from.chars().take(24).collect::<String>())
                .into_owned();
        let subj_trunc = mboxshell::tui::text::sanitize_line(
            &entry.subject.chars().take(39).collect::<String>(),
        )
        .into_owned();
        let size = format_size(entry.length, BINARY);

        println!(
            "  {:<4} {:<17} {:<25} {:<40} {:>8}",
            i + 1,
            date,
            from_trunc,
            subj_trunc,
            size
        );
    }
    println!();
}

/// Print search results as JSON.
fn print_search_results_json(
    entries: &[mboxshell::model::mail::MailEntry],
    results: &[usize],
) -> anyhow::Result<()> {
    let items: Vec<serde_json::Value> = results
        .iter()
        .map(|&idx| {
            let e = &entries[idx];
            serde_json::json!({
                "index": idx,
                "date": e.local_date().to_rfc3339(),
                "from": {
                    "address": e.from.address,
                    "display_name": e.from.display_name,
                },
                "to": e.to.iter().map(|a| serde_json::json!({
                    "address": a.address,
                    "display_name": a.display_name,
                })).collect::<Vec<_>>(),
                "subject": e.subject,
                "message_id": e.message_id,
                "size": e.length,
                "has_attachments": e.has_attachments,
                "labels": e.labels,
            })
        })
        .collect();

    let output = serde_json::json!({
        "result_count": results.len(),
        "results": items,
    });

    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

/// Print statistics in a human-readable table.
fn print_stats_table(
    path: &Path,
    file_size: u64,
    entries: &[mboxshell::model::mail::MailEntry],
    elapsed: std::time::Duration,
    idx_size: u64,
) {
    use humansize::{format_size, BINARY};

    println!();
    println!("  {:<20} {}", i18n::msg_file(), path.display());
    println!(
        "  {:<20} {}",
        i18n::msg_file_size(),
        format_size(file_size, BINARY)
    );
    println!("  {:<20} {}", i18n::msg_message_count(), entries.len());

    if let Some((min, max)) = index_reader::date_range(entries) {
        println!(
            "  {:<20} {} — {}",
            i18n::msg_date_range(),
            min.format("%Y-%m-%d"),
            max.format("%Y-%m-%d")
        );
    }

    if idx_size > 0 {
        println!(
            "  {:<20} {}",
            i18n::msg_index_size(),
            format_size(idx_size, BINARY)
        );
    }

    println!("  {:<20} {:.2?}", i18n::msg_indexing_time(), elapsed);

    let with_att = index_reader::count_with_attachments(entries);
    println!(
        "  {:<20} {} ({:.1}%)",
        i18n::msg_with_attachments(),
        with_att,
        if entries.is_empty() {
            0.0
        } else {
            with_att as f64 / entries.len() as f64 * 100.0
        }
    );

    let (duplicates, unique_ids) = index_reader::count_duplicates(entries);
    println!(
        "  {:<20} {} ({} {})",
        i18n::msg_duplicates(),
        duplicates,
        unique_ids,
        i18n::msg_unique_ids()
    );
    println!(
        "  {:<20} {}",
        i18n::msg_without_message_id(),
        index_reader::count_without_message_id(entries)
    );

    let top = index_reader::top_senders(entries, 10);
    if !top.is_empty() {
        println!();
        println!("  {}:", i18n::msg_top_senders());
        for (sender, count) in &top {
            // The sender comes straight from the mailbox (RFC 2047 can encode
            // any byte), so strip control characters before it reaches the
            // terminal — an ESC here could retitle it or write the clipboard.
            let sender = mboxshell::tui::text::sanitize_line(sender);
            println!("    {count:>6}  {sender}");
        }
    }
    println!();
}

/// Print statistics as JSON.
fn print_stats_json(
    path: &Path,
    file_size: u64,
    entries: &[mboxshell::model::mail::MailEntry],
    elapsed: std::time::Duration,
    idx_size: u64,
) -> anyhow::Result<()> {
    let date_range = index_reader::date_range(entries).map(|(min, max)| {
        serde_json::json!({
            "oldest": min.to_rfc3339(),
            "newest": max.to_rfc3339(),
        })
    });

    let top = index_reader::top_senders(entries, 10);
    let top_json: Vec<serde_json::Value> = top
        .iter()
        .map(|(sender, count)| {
            serde_json::json!({
                "sender": sender,
                "count": count,
            })
        })
        .collect();

    let (duplicates, unique_ids) = index_reader::count_duplicates(entries);

    let stats = serde_json::json!({
        "file": path.to_string_lossy(),
        "file_size": file_size,
        "message_count": entries.len(),
        "date_range": date_range,
        "index_size": idx_size,
        "indexing_time_ms": elapsed.as_millis(),
        "with_attachments": index_reader::count_with_attachments(entries),
        "duplicates": duplicates,
        "unique_ids": unique_ids,
        "without_message_id": index_reader::count_without_message_id(entries),
        "top_senders": top_json,
    });

    println!("{}", serde_json::to_string_pretty(&stats)?);
    Ok(())
}
