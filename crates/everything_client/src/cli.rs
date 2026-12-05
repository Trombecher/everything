//! Command line definitions and dispatch.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Args, Parser, Subcommand, ValueEnum};
use everything_client::{EverythingClient, JsonBlobId, context};

use crate::commands::{self, Error};
use crate::output;

/// The server used when neither the command line nor the environment sets one.
const DEFAULT_SERVER: &str = "http://127.0.0.1:3000";

/// The wire format used for request and response bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// The Agent Text Format; the default.
    Dsl,

    /// The lossless JSON representation.
    Json,
}

/// A client for the Everything knowledge server.
#[derive(Debug, Parser)]
#[command(
    name = "everything_client",
    version,
    about = "Read and write an Everything knowledge base",
    long_about = "A command line client for the Everything knowledge server API. \
                  Output is Agent Text Format by default; pass --format json for \
                  the lossless JSON representation. Run `agent-context` for a \
                  curated onboarding guide. The client speaks plain HTTP; HTTPS \
                  is not supported by this build."
)]
pub struct Cli {
    /// The server base URL.
    #[arg(
        long,
        global = true,
        value_name = "URL",
        default_value = "http://127.0.0.1:3000",
        env = "EVERYTHING_SERVER"
    )]
    pub server: String,

    /// The request timeout in seconds.
    #[arg(
        long,
        global = true,
        value_name = "SECS",
        default_value = "60",
        value_parser = parse_timeout
    )]
    pub timeout: u64,

    /// The response format.
    #[arg(
        long,
        global = true,
        value_name = "FMT",
        value_enum,
        default_value = "dsl"
    )]
    pub format: Format,

    /// Print the backend JSON envelope, or the final validation response,
    /// instead of the unwrapped DSL output.
    #[arg(long, global = true)]
    pub raw: bool,

    /// The command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// A command of the client.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Print the curated onboarding text, or one documentation topic.
    #[command(name = "agent-context")]
    AgentContext {
        /// Append the full guide, grammar, computation, spec, and models.
        #[arg(long, conflicts_with = "topic")]
        full: bool,

        /// Print one topic: guide, grammar, computation, spec, or models.
        topic: Option<String>,
    },

    /// Evaluate one node or object document.
    Evaluate(InputArgs),

    /// Return the properties of one object.
    #[command(name = "values-of")]
    ValuesOf(InputArgs),

    /// Return the values under one constructor.
    #[command(name = "construction-values")]
    ConstructionValues(InputArgs),

    /// Apply one knowledge document.
    #[command(name = "change-statements")]
    ChangeStatements(InputArgs),

    /// Page a lazy set iterator.
    #[command(name = "iterator-values")]
    IteratorValues {
        /// The iterator token returned by evaluate.
        token: u64,

        /// The maximum number of values per page. Required unless --all is
        /// given; with --all it defaults to 100.
        #[arg(
            long,
            value_name = "N",
            required_unless_present = "all",
            value_parser = parse_limit
        )]
        limit: Option<usize>,

        /// The number of values to discard before the first page. With --all
        /// it applies only to the first page.
        #[arg(long, value_name = "N", default_value_t = 0)]
        skip: usize,

        /// Page until the iterator is exhausted. Without --limit, pages hold
        /// 100 values. JSON output is one array of page responses.
        #[arg(long)]
        all: bool,
    },

    /// Delete a lazy set iterator.
    #[command(name = "delete-iterator")]
    DeleteIterator {
        /// The iterator token returned by evaluate.
        token: u64,
    },

    /// List the known atom ids.
    #[command(name = "known-atoms")]
    KnownAtoms {
        /// The maximum number of atoms to print. Must be at least 1.
        #[arg(
            long,
            value_name = "N",
            conflicts_with = "all",
            value_parser = parse_limit
        )]
        limit: Option<usize>,

        /// Print every known atom, ignoring the default limit of 200.
        #[arg(long)]
        all: bool,
    },

    /// Print the path of the served knowledge base.
    #[command(name = "serving-path")]
    ServingPath,

    /// Upload, download, and list blobs.
    Blob {
        /// The blob command to run.
        #[command(subcommand)]
        command: BlobCommand,
    },

    /// Collect blobs that no statement refers to.
    #[command(name = "collect-garbage")]
    CollectGarbage {
        /// Delete the collected blobs. Without this flag it is a dry run.
        #[arg(long)]
        apply: bool,
    },

    /// Validate the complete knowledge.
    ///
    /// With --raw, prints the final validation response JSON only; the NDJSON
    /// progress event stream is not printed.
    Validate {
        /// Print progress events to stderr.
        #[arg(long)]
        progress: bool,
    },
}

/// A blob store command.
#[derive(Debug, Subcommand)]
pub enum BlobCommand {
    /// Upload a file and print the resulting blob id.
    Put {
        /// The file to upload; `-` reads standard input.
        file: PathBuf,
    },

    /// Download a blob.
    Get {
        /// The blob id: exactly 64 lowercase hexadecimal characters.
        id: JsonBlobId,

        /// Write the bytes to this file instead of standard output.
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    },

    /// List the stored blob ids.
    List,
}

/// The input of an endpoint command.
#[derive(Debug, Args)]
pub struct InputArgs {
    /// The inline input; `-` reads standard input.
    #[arg(value_name = "INPUT")]
    pub input: Option<String>,

    /// Read the input from a file.
    #[arg(long, value_name = "PATH", conflicts_with = "input")]
    pub file: Option<PathBuf>,
}

impl Cli {
    /// Runs the command and returns the process exit code.
    pub async fn run(self) -> ExitCode {
        match self.dispatch().await {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    async fn dispatch(self) -> Result<(), Error> {
        let Self {
            server,
            timeout,
            format,
            raw,
            command,
        } = self;

        // `agent-context` is local and must work without a server.
        let command = match command {
            Command::AgentContext { full, topic } => {
                let text = context::render(full, topic.as_deref())?;

                output::write(text.as_bytes())?;
                if !text.ends_with('\n') {
                    output::write(b"\n")?;
                }

                return Ok(());
            }
            command => command,
        };

        let server = normalized_server(&server);
        let client = EverythingClient::new(server)?.with_timeout(Duration::from_secs(timeout));

        match command {
            // Handled above, before the client is constructed.
            Command::AgentContext { .. } => Ok(()),
            Command::Evaluate(args) => commands::evaluate(&client, format, raw, &args).await,
            Command::ValuesOf(args) => commands::values_of(&client, format, raw, &args).await,
            Command::ConstructionValues(args) => {
                commands::construction_values(&client, format, raw, &args).await
            }
            Command::ChangeStatements(args) => {
                commands::change_statements(&client, format, &args).await
            }
            Command::IteratorValues {
                token,
                limit,
                skip,
                all,
            } => commands::iterator_values(&client, format, raw, token, limit, skip, all).await,
            Command::DeleteIterator { token } => commands::delete_iterator(&client, token).await,
            Command::KnownAtoms { limit, all } => {
                commands::known_atoms(&client, format, raw, limit, all).await
            }
            Command::ServingPath => commands::serving_path(&client).await,
            Command::Blob { command } => match command {
                BlobCommand::Put { file } => commands::blob_put(&client, &file).await,
                BlobCommand::Get { id, output } => {
                    commands::blob_get(&client, id, output.as_deref()).await
                }
                BlobCommand::List => commands::blob_list(&client, format, raw).await,
            },
            Command::CollectGarbage { apply } => {
                commands::collect_garbage(&client, format, raw, apply).await
            }
            Command::Validate { progress } => {
                commands::validate(&client, format, raw, progress).await
            }
        }
    }
}

/// Parses a timeout and rejects zero.
fn parse_timeout(value: &str) -> Result<u64, String> {
    let seconds: u64 = value
        .parse()
        .map_err(|_| format!("`{value}` is not a number of seconds"))?;

    if seconds == 0 {
        return Err("timeout must be greater than zero".to_owned());
    }

    Ok(seconds)
}

/// Parses a count that must be at least one.
fn parse_limit(value: &str) -> Result<usize, String> {
    let limit: usize = value
        .parse()
        .map_err(|_| format!("`{value}` is not a number"))?;

    if limit == 0 {
        return Err("limit must be greater than zero".to_owned());
    }

    Ok(limit)
}

/// Returns the configured server, falling back when it is empty.
///
/// An empty `--server ''` or `EVERYTHING_SERVER=` must not produce an invalid
/// URL, so a blank value behaves as if the option were not set.
pub(crate) fn normalized_server(server: &str) -> &str {
    let server = server.trim();

    if server.is_empty() {
        DEFAULT_SERVER
    } else {
        server
    }
}
