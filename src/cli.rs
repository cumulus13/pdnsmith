//! Command line definition.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "pdnsmith", version, about = "Command line client for the PowerDNS Authoritative API")]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Args)]
pub struct Global {
    /// API base URL [default: http://127.0.0.1:8081]
    #[arg(long, global = true, env = "PDNS_API_URL")]
    pub url: Option<String>,
    /// API key (prefer the environment variable or a key file)
    #[arg(long, global = true, env = "PDNS_API_KEY", hide_env_values = true)]
    pub api_key: Option<String>,
    /// Read the API key from a file
    #[arg(long, global = true)]
    pub api_key_file: Option<PathBuf>,
    /// Server id [default: localhost]
    #[arg(long, global = true, env = "PDNS_SERVER_ID")]
    pub server_id: Option<String>,
    /// Profile from the config file
    #[arg(short = 'P', long, global = true, env = "PDNS_PROFILE")]
    pub profile: Option<String>,
    /// Config file path
    #[arg(long, global = true, env = "PDNSMITH_CONFIG")]
    pub config: Option<PathBuf>,
    /// Request timeout in seconds [default: 30]
    #[arg(long, global = true)]
    pub timeout: Option<u64>,
    /// Retries for read requests
    #[arg(long, global = true, default_value_t = 2)]
    pub retries: u32,
    /// Skip TLS certificate verification (dangerous)
    #[arg(long, global = true)]
    pub insecure: bool,
    /// Additional trusted CA certificate (PEM)
    #[arg(long, global = true)]
    pub ca_cert: Option<PathBuf>,
    /// Output format
    #[arg(short, long, global = true, value_enum, default_value_t = Format::Table)]
    pub output: Format,
    /// Print write requests instead of sending them
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Do not ask for confirmation
    #[arg(short, long, global = true)]
    pub yes: bool,
    /// Log requests to stderr
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Table,
    Json,
    Plain,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Kind {
    Native,
    #[value(alias = "primary")]
    Master,
    #[value(alias = "secondary")]
    Slave,
    Producer,
    Consumer,
}

impl Kind {
    pub fn api(self) -> &'static str {
        match self {
            Self::Native => "Native",
            Self::Master => "Master",
            Self::Slave => "Slave",
            Self::Producer => "Producer",
            Self::Consumer => "Consumer",
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum KeyType {
    Ksk,
    Zsk,
    Csk,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Check connectivity, authentication and server version
    Doctor,
    /// Inspect the server
    #[command(subcommand)]
    Server(ServerCmd),
    /// Manage zones
    #[command(subcommand)]
    Zone(ZoneCmd),
    /// Manage records (RRsets)
    #[command(subcommand)]
    Record(RecordCmd),
    /// Manage DNSSEC
    #[command(subcommand)]
    Dnssec(DnssecCmd),
    /// Manage zone metadata
    #[command(subcommand)]
    Metadata(MetadataCmd),
    /// Manage TSIG keys
    #[command(subcommand)]
    Tsig(TsigCmd),
    /// Manage autoprimaries
    #[command(subcommand)]
    Autoprimary(AutoprimaryCmd),
    /// Manage views (PowerDNS 5.0+)
    #[command(subcommand)]
    View(ViewCmd),
    /// Manage networks for views (PowerDNS 5.0+)
    #[command(subcommand)]
    Network(NetworkCmd),
    /// Search zones, records and comments (wildcards: * and ?)
    Search {
        query: String,
        #[arg(long, default_value_t = 100)]
        max: u32,
        #[arg(long = "type", default_value = "all", value_parser = ["all", "zone", "record", "comment"])]
        object_type: String,
    },
    /// Manage the server cache
    #[command(subcommand)]
    Cache(CacheCmd),
    /// Print Prometheus metrics
    Metrics,
    /// Call any API endpoint, relative to /api/v1
    Api {
        #[arg(value_parser = ["GET", "POST", "PUT", "PATCH", "DELETE"], ignore_case = true)]
        method: String,
        path: String,
        /// JSON body, or @file, or @- for stdin
        #[arg(short, long)]
        data: Option<String>,
    },
    /// Inspect configuration profiles
    #[command(subcommand)]
    Profile(ProfileCmd),
    /// Generate shell completions
    Completions { shell: clap_complete::Shell },
    /// Print the man page
    Man,
}

#[derive(Debug, Subcommand)]
pub enum ServerCmd {
    List,
    Show,
    Config,
    Stats {
        #[arg(long)]
        name: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct ZoneOptions {
    #[arg(long = "primary", value_delimiter = ',')]
    pub primaries: Vec<String>,
    #[arg(long)]
    pub account: Option<String>,
    #[arg(long)]
    pub catalog: Option<String>,
    #[arg(long)]
    pub soa_edit: Option<String>,
    #[arg(long)]
    pub soa_edit_api: Option<String>,
    #[arg(long)]
    pub api_rectify: Option<bool>,
    #[arg(long)]
    pub nsec3param: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum ZoneCmd {
    /// List zones
    List {
        /// Only names containing this text
        #[arg(long)]
        filter: Option<String>,
    },
    /// Show zone properties
    Show { zone: String },
    /// Create a zone
    Create {
        zone: String,
        #[arg(long, value_enum, default_value_t = Kind::Native)]
        kind: Kind,
        #[arg(long = "ns", value_delimiter = ',')]
        nameservers: Vec<String>,
        #[arg(long)]
        dnssec: bool,
        #[command(flatten)]
        options: ZoneOptions,
    },
    /// Change zone properties
    Update {
        zone: String,
        #[arg(long, value_enum)]
        kind: Option<Kind>,
        #[command(flatten)]
        options: ZoneOptions,
    },
    /// Delete a zone with all its data
    Delete { zone: String },
    /// Print the zone in AXFR text format
    Export { zone: String },
    /// Create a zone from a BIND style zone file
    Import {
        zone: String,
        file: PathBuf,
        #[arg(long, value_enum, default_value_t = Kind::Native)]
        kind: Kind,
    },
    /// Send NOTIFY to secondaries
    Notify { zone: String },
    /// Retrieve a secondary zone from its primary
    Retrieve {
        zone: String,
        #[arg(long)]
        primary: Option<String>,
    },
    /// Rectify DNSSEC data
    Rectify { zone: String },
    /// Dump RRsets as JSON (input for plan and apply)
    Dump { zone: String },
    /// Show what apply would change
    Plan(ApplyArgs),
    /// Make the zone match a JSON file, in one atomic request
    Apply(ApplyArgs),
}

#[derive(Debug, Args)]
pub struct ApplyArgs {
    /// JSON file in the `zone dump` format
    pub file: PathBuf,
    /// Delete RRsets absent from the file (apex SOA and NS are kept)
    #[arg(long)]
    pub prune: bool,
    /// Also manage the SOA record
    #[arg(long)]
    pub include_soa: bool,
}

#[derive(Debug, Args)]
pub struct Rr {
    pub zone: String,
    /// Record name: @, relative or absolute
    pub name: String,
    /// Record type, for example A or MX
    pub rtype: String,
}

#[derive(Debug, Args)]
pub struct Edit {
    #[command(flatten)]
    pub rr: Rr,
    #[arg(required = true)]
    pub contents: Vec<String>,
    /// TTL in seconds [default: existing TTL, else 3600]
    #[arg(long)]
    pub ttl: Option<u32>,
    /// Send content exactly as typed
    #[arg(long)]
    pub raw: bool,
    /// Read-modify-write for servers without EXTEND/PRUNE (before 4.9.12 / 5.0.2)
    #[arg(long)]
    pub compat: bool,
}

#[derive(Debug, Subcommand)]
pub enum RecordCmd {
    List {
        zone: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long = "type")]
        rtype: Option<String>,
    },
    /// Add values to an RRset
    Add(Edit),
    /// Replace an RRset
    Set(Edit),
    /// Remove values from an RRset
    Remove(Edit),
    /// Delete a whole RRset
    Delete(Rr),
    /// Enable all records of an RRset
    Enable(Rr),
    /// Disable all records of an RRset
    Disable(Rr),
    /// Set or clear the RRset comment
    Comment {
        #[command(flatten)]
        rr: Rr,
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        text: Option<String>,
        #[arg(long)]
        clear: bool,
        #[arg(long, default_value = "pdnsmith")]
        account: String,
    },
}

#[derive(Debug, Args)]
pub struct KeyRef {
    pub zone: String,
    pub id: u64,
}

#[derive(Debug, Subcommand)]
pub enum DnssecCmd {
    List { zone: String },
    Show {
        #[command(flatten)]
        key: KeyRef,
        #[arg(long)]
        show_private: bool,
    },
    /// Generate a key
    Add {
        zone: String,
        #[arg(long = "type", value_enum, default_value_t = KeyType::Csk)]
        keytype: KeyType,
        #[arg(long)]
        algorithm: Option<String>,
        #[arg(long)]
        bits: Option<u32>,
        #[arg(long)]
        inactive: bool,
        #[arg(long)]
        unpublished: bool,
    },
    /// Import an ISC format private key
    Import {
        zone: String,
        file: PathBuf,
        #[arg(long = "type", value_enum, default_value_t = KeyType::Csk)]
        keytype: KeyType,
        #[arg(long)]
        inactive: bool,
    },
    Activate(KeyRef),
    Deactivate(KeyRef),
    Publish(KeyRef),
    Unpublish(KeyRef),
    Delete(KeyRef),
    /// Print DS records for the parent zone
    Ds { zone: String },
    /// Sign the zone
    Enable { zone: String },
    /// Remove DNSSEC from the zone
    Disable { zone: String },
}

#[derive(Debug, Subcommand)]
pub enum MetadataCmd {
    List { zone: String },
    Get { zone: String, kind: String },
    /// Replace all values of a kind
    Set { zone: String, kind: String, #[arg(required = true)] values: Vec<String> },
    /// Append values to a kind
    Add { zone: String, kind: String, #[arg(required = true)] values: Vec<String> },
    Delete { zone: String, kind: String },
}

#[derive(Debug, Subcommand)]
pub enum TsigCmd {
    List,
    Show {
        id: String,
        #[arg(long)]
        show_secret: bool,
    },
    /// Create a key; the server generates the secret unless a file is given
    Create {
        name: String,
        #[arg(long, default_value = "hmac-sha256")]
        algorithm: String,
        #[arg(long)]
        key_file: Option<PathBuf>,
    },
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        algorithm: Option<String>,
        #[arg(long)]
        key_file: Option<PathBuf>,
    },
    Delete { id: String },
}

#[derive(Debug, Subcommand)]
pub enum AutoprimaryCmd {
    List,
    Add {
        ip: String,
        nameserver: String,
        #[arg(long)]
        account: Option<String>,
    },
    Delete { ip: String, nameserver: String },
}

#[derive(Debug, Subcommand)]
pub enum ViewCmd {
    List,
    Show { view: String },
    /// Add a zone variant (example.org..variant) to a view
    Add { view: String, zone: String },
    Remove { view: String, zone: String },
}

#[derive(Debug, Subcommand)]
pub enum NetworkCmd {
    List,
    /// Show the view of a network such as 192.0.2.0/24
    Show { cidr: String },
    Set { cidr: String, view: String },
    Unset { cidr: String },
}

#[derive(Debug, Subcommand)]
pub enum CacheCmd {
    /// Flush a domain from the cache
    Flush { domain: String },
}

#[derive(Debug, Subcommand)]
pub enum ProfileCmd {
    /// List profile names (never prints secrets)
    List,
    /// Print the config file path
    Path,
}
