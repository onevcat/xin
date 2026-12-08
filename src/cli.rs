use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "xin",
    version,
    about = "Agent-first JMAP CLI (Fastmail-first)",
    after_help = "Examples:\n  # Fastmail: store token (bootstraps a minimal config if missing)\n  xin auth set-token fmu1-xxxxx\n\n  # Search inbox (stable JSON by default)\n  xin search \"in:inbox seen:false\" --max 10\n\n  # Agent pipeline: inbox → subjects\n  xin messages search \"in:inbox\" --max 200 | jq -r '.data.items[] | (.subject // \"\")'\n\n  # Next inbox item\n  xin inbox next\n\n  # Human-friendly output (not a stability contract)\n  xin --plain search \"in:inbox\" --max 20\n\nNotes:\n  - Default output is stable JSON (agent-first).\n  - For humans, use --plain."
)]
pub struct Cli {
    /// Output JSON to stdout (default).
    #[arg(long, global = true, conflicts_with = "plain")]
    pub json: bool,

    /// Output plain text for humans (TSV/block). JSON is the stable contract.
    #[arg(long, global = true, conflicts_with = "json")]
    pub plain: bool,

    /// Skip confirmations for destructive commands.
    #[arg(long, global = true)]
    pub force: bool,

    /// Never prompt; fail instead.
    #[arg(long, global = true)]
    pub no_input: bool,

    /// Show intended changes without applying.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Choose a configured account (when multiple).
    #[arg(long, global = true)]
    pub account: Option<String>,

    /// Verbose logging.
    #[arg(long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Search (thread-like by default).
    Search(SearchArgs),

    /// Per-email search commands.
    Messages {
        #[command(subcommand)]
        command: MessagesCommand,
    },

    /// Get a single email.
    Get(GetArgs),

    /// Thread operations.
    Thread {
        #[command(subcommand)]
        command: ThreadCommand,
    },

    /// Download an attachment.
    Attachment(AttachmentArgs),

    /// Print webmail URL(s) (Fastmail-only).
    Url(UrlArgs),

    /// Archive emails.
    Archive(ArchiveArgs),

    /// Mark emails as read.
    Read(ReadArgs),

    /// Mark emails as unread.
    Unread(UnreadArgs),

    /// Move emails to trash.
    Trash(TrashArgs),

    /// Batch operations.
    Batch {
        #[command(subcommand)]
        command: BatchCommand,
    },

    /// Inbox-zero helpers.
    Inbox {
        #[command(subcommand)]
        command: InboxCommand,
    },

    /// Labels (mailboxes) operations.
    Labels {
        #[command(subcommand)]
        command: LabelsCommand,
    },

    /// Mailboxes operations (alias of labels).
    Mailboxes {
        #[command(subcommand)]
        command: LabelsCommand,
    },

    /// Identities operations.
    Identities {
        #[command(subcommand)]
        command: IdentitiesCommand,
    },

    /// Send an email.
    Send(SendArgs),

    /// Reply to an email by emailId (JMAP Email id).
    Reply(ReplyArgs),

    /// Drafts operations.
    Drafts {
        #[command(subcommand)]
        command: DraftsCommand,
    },

    /// History / changes.
    History(HistoryArgs),

    /// Watch for email changes (polling Email/changes; NDJSON stream).
    Watch(WatchArgs),

    /// Config file operations.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },

    /// Credential helpers.
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
}

// --- Read

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin search \"in:inbox\" --max 20\n  xin search \"in:inbox seen:false\" --max 20\n  xin search \"from:github subject:release\" --max 10\n  xin search \"has:attachment after:2026-01-01\" --max 20\n  xin search \"-in:trash\" --max 20\n  xin search \"or:(from:github | from:atlassian) seen:false\" --max 20\n  xin search --filter-json @filter.json --max 50\n\nQuery sugar (not Gmail-compatible):\n  from:<text> to:<text> cc:<text> bcc:<text>\n  subject:<text> text:<text>\n  in:<mailbox> (role/name/id; e.g. inbox, trash, junk, archive)\n  seen:true|false flagged:true|false\n  has:attachment after:<YYYY-MM-DD> before:<YYYY-MM-DD>\n  -term (NOT), or:(a | b)\n\nTips:\n  - Quote multi-term queries.\n  - Use --filter-json for precise server-owned filters (accepts @/path.json)."
)]
pub struct SearchArgs {
    #[arg(value_name = "QUERY", allow_hyphen_values = true)]
    pub query: Option<String>,

    #[arg(long = "max")]
    pub max: Option<usize>,

    #[arg(long)]
    pub page: Option<String>,

    #[arg(long)]
    pub oldest: bool,

    #[arg(long = "filter-json")]
    pub filter_json: Option<String>,

    #[arg(long = "collapse-threads")]
    pub collapse_threads: Option<bool>,

    #[arg(long, value_enum, default_value_t = SortKey::ReceivedAt)]
    pub sort: SortKey,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    ReceivedAt,
}

#[derive(Subcommand, Debug)]
pub enum MessagesCommand {
    Search(MessagesSearchArgs),
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin messages search \"in:inbox\" --max 50\n  xin messages search \"from:github\" --max 20\n  xin messages search --filter-json @filter.json --max 50\n\nNotes:\n  - Default output is stable JSON."
)]
pub struct MessagesSearchArgs {
    #[arg(value_name = "QUERY", allow_hyphen_values = true)]
    pub query: Option<String>,

    #[arg(long = "max")]
    pub max: Option<usize>,

    #[arg(long)]
    pub page: Option<String>,

    #[arg(long = "filter-json")]
    pub filter_json: Option<String>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin get <emailId>\n  xin get <emailId> --format full\n  xin get <emailId> --headers message-id,in-reply-to\n\nNotes:\n  - --format metadata is fast and stable for agents.\n  - --format full may include truncation warnings in meta.warnings."
)]
pub struct GetArgs {
    pub email_id: String,

    #[arg(long, value_enum, default_value_t = GetFormat::Metadata)]
    pub format: GetFormat,

    /// Max bytes to fetch per body value (only used by --format full). Default: 262144.
    #[arg(long = "max-body-bytes")]
    pub max_body_bytes: Option<usize>,

    #[arg(long)]
    pub headers: Option<String>,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetFormat {
    Metadata,
    Full,
    Raw,
}

#[derive(Subcommand, Debug)]
pub enum ThreadCommand {
    Get(ThreadGetArgs),
    Attachments(ThreadAttachmentsArgs),
    Modify(ThreadModifyArgs),
    Archive(ThreadArchiveArgs),
    Read(ThreadReadArgs),
    Unread(ThreadUnreadArgs),
    Trash(ThreadTrashArgs),
    Delete(ThreadDeleteArgs),
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin thread get <threadId>\n  xin thread get <threadId> --full"
)]
pub struct ThreadGetArgs {
    pub thread_id: String,

    #[arg(long)]
    pub full: bool,
}

#[derive(Args, Debug)]
#[command(after_help = "Examples:\n  xin thread attachments <threadId>")]
pub struct ThreadAttachmentsArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
pub struct ThreadModifyArgs {
    pub thread_id: String,

    #[arg(long = "add")]
    pub add: Vec<String>,

    #[arg(long = "remove")]
    pub remove: Vec<String>,

    #[arg(long)]
    pub add_mailbox: Vec<String>,

    #[arg(long)]
    pub remove_mailbox: Vec<String>,

    #[arg(long)]
    pub add_keyword: Vec<String>,

    #[arg(long)]
    pub remove_keyword: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ThreadArchiveArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
pub struct ThreadReadArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
pub struct ThreadUnreadArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
pub struct ThreadTrashArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
pub struct ThreadDeleteArgs {
    pub thread_id: String,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin attachment <emailId> <blobId>\n  xin attachment <emailId> <blobId> --out ./file.bin"
)]
pub struct AttachmentArgs {
    pub email_id: String,
    pub blob_id: String,

    #[arg(long)]
    pub out: Option<String>,

    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Args, Debug)]
pub struct UrlArgs {
    pub ids: Vec<String>,
}

// --- Organize

#[derive(Args, Debug)]
pub struct ArchiveArgs {
    pub email_ids: Vec<String>,

    #[arg(long)]
    pub whole_thread: bool,
}

#[derive(Args, Debug)]
pub struct ReadArgs {
    pub email_ids: Vec<String>,

    #[arg(long)]
    pub whole_thread: bool,
}

#[derive(Args, Debug)]
pub struct UnreadArgs {
    pub email_ids: Vec<String>,

    #[arg(long)]
    pub whole_thread: bool,
}

#[derive(Args, Debug)]
pub struct TrashArgs {
    pub email_ids: Vec<String>,

    #[arg(long)]
    pub whole_thread: bool,
}

#[derive(Subcommand, Debug)]
pub enum BatchCommand {
    Modify(BatchModifyArgs),
    Delete(BatchDeleteArgs),
}

#[derive(Subcommand, Debug)]
pub enum InboxCommand {
    /// Get the next email to process from Inbox.
    Next(InboxNextArgs),

    /// Apply an action to an email (and optionally its whole thread).
    Do(InboxDoArgs),
}

#[derive(Args, Debug)]
pub struct InboxNextArgs {
    /// Include already-seen emails (default: only unread).
    #[arg(long)]
    pub all: bool,

    /// Oldest-first (default: newest-first).
    #[arg(long)]
    pub oldest: bool,

    /// Max number of items to return (default: 1).
    #[arg(long = "max")]
    pub max: Option<usize>,

    /// Additional sugar query appended with AND.
    #[arg(value_name = "QUERY", allow_hyphen_values = true)]
    pub query: Option<String>,

    /// Page token (from meta.nextPage).
    #[arg(long)]
    pub page: Option<String>,
}

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum InboxAction {
    Archive,
    Trash,
    Read,
    Unread,
}

#[derive(Args, Debug)]
pub struct InboxDoArgs {
    pub email_id: String,

    #[arg(value_enum)]
    pub action: InboxAction,

    /// Apply to the whole thread containing the given email.
    #[arg(long)]
    pub whole_thread: bool,
}

#[derive(Args, Debug)]
pub struct BatchModifyArgs {
    pub email_ids: Vec<String>,

    #[arg(long = "add")]
    pub add: Vec<String>,

    #[arg(long = "remove")]
    pub remove: Vec<String>,

    #[arg(long)]
    pub add_mailbox: Vec<String>,

    #[arg(long)]
    pub remove_mailbox: Vec<String>,

    #[arg(long)]
    pub add_keyword: Vec<String>,

    #[arg(long)]
    pub remove_keyword: Vec<String>,
}

#[derive(Args, Debug)]
pub struct BatchDeleteArgs {
    pub email_ids: Vec<String>,
}

// --- Labels / Mailboxes

#[derive(Subcommand, Debug)]
pub enum LabelsCommand {
    List(LabelsListArgs),
    Get(LabelsGetArgs),
    Create(LabelsCreateArgs),
    Rename(LabelsRenameArgs),
    Delete(LabelsDeleteArgs),
    Modify(LabelsModifyArgs),
}

#[derive(Args, Debug)]
pub struct LabelsListArgs {}

#[derive(Args, Debug)]
pub struct LabelsGetArgs {
    pub mailbox: String,
}

#[derive(Args, Debug)]
pub struct LabelsCreateArgs {
    pub name: String,

    #[arg(long)]
    pub parent: Option<String>,

    #[arg(long)]
    pub role: Option<String>,

    #[arg(long)]
    pub subscribe: Option<bool>,
}

#[derive(Args, Debug)]
pub struct LabelsRenameArgs {
    pub mailbox_id: String,

    #[arg(long)]
    pub name: String,
}

#[derive(Args, Debug)]
pub struct LabelsDeleteArgs {
    pub mailbox_id: String,

    #[arg(long)]
    pub remove_emails: bool,
}

#[derive(Args, Debug)]
pub struct LabelsModifyArgs {
    pub mailbox_id: String,

    #[arg(long)]
    pub name: Option<String>,

    #[arg(long)]
    pub parent: Option<String>,

    #[arg(long = "sort-order")]
    pub sort_order: Option<i32>,

    #[arg(long)]
    pub subscribe: Option<bool>,
}

// --- Write

#[derive(Subcommand, Debug)]
pub enum IdentitiesCommand {
    List,
    Get(IdentitiesGetArgs),
}

#[derive(Args, Debug)]
pub struct IdentitiesGetArgs {
    pub id: String,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin send --to bob@example.com --subject \"Hello\" --text \"hi\"\n  xin send --to bob@example.com --subject \"Hello\" --text @body.txt --attach ./a.pdf\n  xin send --to bob@example.com --subject \"Hello\" --body-html @body.html\n  xin send --to bob@example.com --subject \"Hello\" --text \"hi\" --identity alice@example.com"
)]
pub struct SendArgs {
    /// Recipient(s). Can be specified multiple times.
    #[arg(long, required = true, num_args = 1..)]
    pub to: Vec<String>,

    #[arg(long)]
    pub subject: String,

    /// Plain text body. Supports @/path/to/file.txt
    #[arg(long)]
    pub text: Option<String>,

    /// HTML body. Supports @/path/to/file.html
    #[arg(long = "body-html")]
    pub body_html: Option<String>,

    #[arg(long)]
    pub cc: Vec<String>,

    #[arg(long)]
    pub bcc: Vec<String>,

    /// Add attachment(s) by local file path.
    #[arg(long = "attach")]
    pub attach: Vec<String>,

    /// Identity to send as: id, email, or an address covered by a wildcard (*@domain) identity.
    #[arg(long)]
    pub identity: Option<String>,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin reply <emailId> --text \"Reply text\"\n  xin reply <emailId> --reply-all --text \"Reply all\"\n  xin reply <emailId> --to other@example.com --text \"Custom recipients\"\n\nNotes:\n  - <emailId> is the JMAP Email id (from `xin search`, `xin messages search`, or `xin inbox next`)."
)]
pub struct ReplyArgs {
    /// Original email id (JMAP Email id).
    pub email_id: String,

    /// Reply-all: include original recipients (To + Cc) in CC.
    #[arg(long = "reply-all")]
    pub reply_all: bool,

    /// Override To recipients (otherwise inferred from original From).
    #[arg(long, num_args = 1..)]
    pub to: Vec<String>,

    /// Override CC recipients (in addition to reply-all inferred CC).
    #[arg(long)]
    pub cc: Vec<String>,

    /// BCC recipients.
    #[arg(long)]
    pub bcc: Vec<String>,

    /// Subject override. Default: `Re: <original subject>`.
    #[arg(long)]
    pub subject: Option<String>,

    /// Plain text body. Supports @/path/to/file.txt
    #[arg(long)]
    pub text: Option<String>,

    /// HTML body. Supports @/path/to/file.html
    #[arg(long = "body-html")]
    pub body_html: Option<String>,

    /// Add attachment(s) by local file path.
    #[arg(long = "attach")]
    pub attach: Vec<String>,

    /// Identity to send as: id, email, or an address covered by a wildcard (*@domain) identity.
    #[arg(long)]
    pub identity: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum DraftsCommand {
    List(DraftsListArgs),
    Get(DraftsGetArgs),
    Create(DraftsCreateArgs),
    /// Metadata-only update that MUST NOT change the draft id.
    ///
    /// In v0, JMAP Email properties like subject/from/to/body/attachments are (RFC 8621)
    /// immutable, and some servers (e.g. Stalwart) reject changing them via Email/set(update).
    /// Use `drafts rewrite` to change message content.
    Update(DraftsUpdateArgs),
    /// Rewrite a draft's message content by creating a new draft and replacing the old one.
    Rewrite(DraftsRewriteArgs),
    /// Remove draft(s) from the Drafts mailbox (non-destructive).
    Delete(DraftsDeleteArgs),
    /// Permanently destroy draft email(s). Requires global --force.
    Destroy(DraftsDestroyArgs),
    Send(DraftsSendArgs),
}

#[derive(Args, Debug)]
pub struct DraftsListArgs {
    #[arg(long = "max")]
    pub max: Option<usize>,

    #[arg(long)]
    pub page: Option<String>,
}

#[derive(Args, Debug)]
pub struct DraftsGetArgs {
    pub draft_email_id: String,

    #[arg(long, value_enum, default_value_t = GetFormat::Metadata)]
    pub format: GetFormat,
}

#[derive(Args, Debug)]
pub struct DraftsCreateArgs {
    #[arg(long)]
    pub to: Vec<String>,

    #[arg(long)]
    pub subject: Option<String>,

    #[arg(long)]
    pub body: Option<String>,

    #[arg(long = "body-file")]
    pub body_file: Option<String>,

    #[arg(long = "body-html")]
    pub body_html: Option<String>,

    #[arg(long)]
    pub cc: Vec<String>,

    #[arg(long)]
    pub bcc: Vec<String>,

    #[arg(long = "attach")]
    pub attach: Vec<String>,

    #[arg(long)]
    pub identity: Option<String>,
}

#[derive(Args, Debug)]
pub struct DraftsUpdateArgs {
    pub draft_email_id: String,

    /// Auto route: mailbox if resolvable, otherwise keyword.
    #[arg(long = "add")]
    pub add: Vec<String>,

    /// Auto route: mailbox if resolvable, otherwise keyword.
    #[arg(long = "remove")]
    pub remove: Vec<String>,

    #[arg(long)]
    pub add_mailbox: Vec<String>,

    #[arg(long)]
    pub remove_mailbox: Vec<String>,

    #[arg(long)]
    pub add_keyword: Vec<String>,

    #[arg(long)]
    pub remove_keyword: Vec<String>,
}

#[derive(Args, Debug)]
pub struct DraftsRewriteArgs {
    pub draft_email_id: String,

    /// Destroy the old draft after rewriting. Requires global --force.
    #[arg(long)]
    pub destroy_old: bool,

    #[arg(long, num_args = 1..)]
    pub to: Option<Vec<String>>,

    #[arg(long)]
    pub subject: Option<String>,

    #[arg(long)]
    pub body: Option<String>,

    #[arg(long = "body-file")]
    pub body_file: Option<String>,

    #[arg(long = "body-html")]
    pub body_html: Option<String>,

    #[arg(long, num_args = 1..)]
    pub cc: Option<Vec<String>>,

    #[arg(long, num_args = 1..)]
    pub bcc: Option<Vec<String>>,

    /// Add attachment(s) by local file path.
    #[arg(long = "attach")]
    pub attach: Vec<String>,

    /// Replace existing attachments (default: append).
    #[arg(long)]
    pub replace_attachments: bool,

    /// Remove all attachments.
    #[arg(long)]
    pub clear_attachments: bool,

    /// Update From identity for this draft (id or email).
    #[arg(long)]
    pub identity: Option<String>,
}

#[derive(Args, Debug)]
pub struct DraftsDeleteArgs {
    pub draft_email_ids: Vec<String>,
}

#[derive(Args, Debug)]
pub struct DraftsDestroyArgs {
    pub draft_email_ids: Vec<String>,
}

#[derive(Args, Debug)]
pub struct DraftsSendArgs {
    pub draft_email_id: String,

    #[arg(long)]
    pub identity: Option<String>,
}

// --- Config / auth

#[derive(Subcommand, Debug)]
pub enum ConfigCommand {
    /// Initialize a minimal config file (fastmail default) if missing.
    Init,

    /// List configured accounts.
    List,

    /// Set the default account.
    SetDefault(ConfigSetDefaultArgs),

    /// Show config (secrets are never printed).
    Show(ConfigShowArgs),
}

#[derive(Args, Debug)]
pub struct ConfigSetDefaultArgs {
    pub account: String,
}

#[derive(Args, Debug)]
pub struct ConfigShowArgs {
    /// Show the merged effective config (CLI/env/config), without secrets.
    #[arg(long)]
    pub effective: bool,
}

#[derive(Subcommand, Debug)]
pub enum AuthCommand {
    /// Store a bearer token for an account (writes tokenFile and updates config).
    SetToken(AuthSetTokenArgs),
}

#[derive(Args, Debug)]
pub struct AuthSetTokenArgs {
    /// The bearer token value.
    pub token: String,
}

// --- History / watch

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin history\n  xin history --since <state>\n  xin history --since <state> --hydrate\n\nPaging:\n  - If meta.nextPage is set, continue with: xin history --page <TOKEN>"
)]
pub struct HistoryArgs {
    #[arg(long)]
    pub since: Option<String>,

    #[arg(long = "max")]
    pub max: Option<usize>,

    #[arg(long)]
    pub page: Option<String>,

    /// When set, also fetch a summary for changed emails (created/updated) via Email/get.
    #[arg(long)]
    pub hydrate: bool,
}

#[derive(Args, Debug)]
#[command(
    after_help = "Examples:\n  xin watch --checkpoint /tmp/xin.watch.token\n  xin watch --since <state> --once\n\nNotes:\n  - Default output is NDJSON stream for agents.\n  - Use --pretty for human-friendly pretty JSON.\n  - Use --no-envelope for stream-only output (no final envelope line)."
)]
pub struct WatchArgs {
    /// Start watching from this state (like history --since).
    #[arg(long)]
    pub since: Option<String>,

    /// Max changes per poll.
    #[arg(long = "max")]
    pub max: Option<usize>,

    /// Page token (source of truth for since/max).
    #[arg(long)]
    pub page: Option<String>,

    /// When set, also fetch a summary for changed emails (created/updated) via Email/get.
    #[arg(long)]
    pub hydrate: bool,

    /// Poll interval in milliseconds when there are no changes.
    #[arg(long, default_value_t = 8000)]
    pub interval_ms: u64,

    /// Random jitter added to interval (milliseconds).
    #[arg(long, default_value_t = 600)]
    pub jitter_ms: u64,

    /// Persist the latest page token to this file (and resume from it if present).
    #[arg(long)]
    pub checkpoint: Option<std::path::PathBuf>,

    /// Exit after reaching a stable point (no more changes).
    #[arg(long)]
    pub once: bool,

    /// Human-friendly output (default is NDJSON for agents).
    #[arg(long)]
    pub pretty: bool,

    /// Do not print the final xin JSON envelope line (stream-only).
    #[arg(long)]
    pub no_envelope: bool,
}
