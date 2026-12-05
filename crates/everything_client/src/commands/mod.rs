//! Command handlers for the `everything_client` binary.
//!
//! Rendering is kept in small pure functions so that it can be tested without
//! a server. The async handlers only handle input and transport.

#[cfg(test)]
mod tests;

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use everything_client::{
    DslEvaluateResponse, DslIteratorPage, DslValues, EverythingClient, JsonAtom, JsonBlobId,
    JsonChangeStatementsRequest, JsonCollectGarbageResponse, JsonConstructionValuesRequest,
    JsonObject, JsonValidationResponse,
};

use crate::cli::{Format, InputArgs};
use crate::output;

/// The number of atoms shown by `known-atoms` when no limit is given.
const DEFAULT_KNOWN_ATOMS_LIMIT: usize = 200;

/// The page size used by `iterator-values --all` when no limit is given.
const DEFAULT_PAGE_SIZE: usize = 100;

/// The maximum number of pages that `iterator-values --all` fetches.
const MAX_ITERATOR_PAGES: usize = 10_000;

/// An error returned by a command handler.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The API client failed.
    #[error(transparent)]
    Client(#[from] everything_client::Error),

    /// The input file could not be read.
    #[error("failed to read `{}`: {source}", path.display())]
    ReadFile {
        /// The path that was read.
        path: PathBuf,

        /// The underlying error.
        source: io::Error,
    },

    /// Standard input could not be read.
    #[error("failed to read standard input: {0}")]
    ReadStdin(io::Error),

    /// Standard output could not be written.
    #[error("failed to write standard output: {0}")]
    Write(#[from] io::Error),

    /// The output file could not be written.
    #[error("failed to write `{}`: {source}", path.display())]
    WriteFile {
        /// The path that was written.
        path: PathBuf,

        /// The underlying error.
        source: io::Error,
    },

    /// A JSON input or output document was invalid.
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),

    /// The server violated the iterator protocol.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// The agent context could not be rendered.
    #[error(transparent)]
    Context(#[from] everything_client::context::ContextError),
}

/// Resolves the input of an endpoint command.
///
/// A file wins over the positional argument, `-` reads standard input, and an
/// absent positional argument also reads standard input. The command line
/// declares the file and the positional argument as conflicting.
pub fn resolve_input(
    input: Option<&str>,
    file: Option<&Path>,
    stdin: &mut impl Read,
) -> Result<String, Error> {
    if let Some(path) = file {
        return fs::read_to_string(path).map_err(|source| Error::ReadFile {
            path: path.to_owned(),
            source,
        });
    }

    if let Some(input) = input
        && input != "-"
    {
        return Ok(input.to_owned());
    }

    let mut text = String::new();
    stdin.read_to_string(&mut text).map_err(Error::ReadStdin)?;

    Ok(text)
}

/// Evaluates one node or object document.
pub async fn evaluate(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    args: &InputArgs,
) -> Result<(), Error> {
    let source = resolve_args(args)?;

    match format {
        Format::Dsl => {
            let response = client.dsl().evaluate(&source).await?;

            if raw {
                print_json(&response)
            } else {
                output::line(&format_evaluate(&response))?;
                Ok(())
            }
        }
        Format::Json => {
            let object: JsonObject = parse_json(&source)?;
            let response = client.json().evaluate(&object).await?;

            print_json(&response)
        }
    }
}

/// Returns the properties of one object.
pub async fn values_of(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    args: &InputArgs,
) -> Result<(), Error> {
    let source = resolve_args(args)?;

    match format {
        Format::Dsl => {
            let values = client.dsl().values_of(&source).await?;

            if raw {
                print_json(&values)
            } else {
                output::line(&format_values(&values))?;
                Ok(())
            }
        }
        Format::Json => {
            let object: JsonObject = parse_json(&source)?;
            let values = client.json().values_of(&object).await?;

            print_json(&values)
        }
    }
}

/// Returns the values under one constructor.
pub async fn construction_values(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    args: &InputArgs,
) -> Result<(), Error> {
    let source = resolve_args(args)?;

    match format {
        Format::Dsl => {
            let values = client.dsl().construction_values(&source).await?;

            if raw {
                print_json(&values)
            } else {
                output::line(&format_values(&values))?;
                Ok(())
            }
        }
        Format::Json => {
            let request: JsonConstructionValuesRequest = parse_json(&source)?;
            let values = client.json().construction_values(&request).await?;

            print_json(&values)
        }
    }
}

/// Applies one knowledge document.
pub async fn change_statements(
    client: &EverythingClient,
    format: Format,
    args: &InputArgs,
) -> Result<(), Error> {
    let source = resolve_args(args)?;

    match format {
        Format::Dsl => client.dsl().change_statements(&source).await?,
        Format::Json => {
            let request: JsonChangeStatementsRequest = parse_json(&source)?;

            client.json().change_statements(&request).await?;
        }
    }

    output::line("ok")?;

    Ok(())
}

/// Returns one page or all pages of a lazy set iterator.
///
/// With `--all`, every page is fetched before anything is written, so a later
/// failure does not leave partial output behind. In JSON mode the pages are
/// written as one array; in DSL mode every page is written once.
pub async fn iterator_values(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    token: u64,
    limit: Option<usize>,
    skip: usize,
    all: bool,
) -> Result<(), Error> {
    let page_size = if all {
        limit.unwrap_or(DEFAULT_PAGE_SIZE)
    } else {
        limit.ok_or_else(|| Error::Protocol("--limit is required without --all".to_owned()))?
    };

    match format {
        Format::Dsl => {
            let mut pages = Vec::new();
            let mut skip = skip;

            loop {
                ensure_page_capacity(pages.len())?;

                let page = client.dsl().iterator_values(token, skip, page_size).await?;

                if !page.exhausted && page_is_empty(&page) {
                    return Err(Error::Protocol(
                        "the iterator returned an empty page without being exhausted".to_owned(),
                    ));
                }

                if page.exhausted || !all {
                    pages.push(page);
                    break;
                }

                pages.push(page);
                skip = 0;
            }

            let mut rendered = String::new();
            for page in &pages {
                if raw {
                    rendered.push_str(&serde_json::to_string_pretty(page)?);
                } else {
                    rendered.push_str(&format_iterator_page(page));
                }
                rendered.push('\n');
            }

            output::write(rendered.as_bytes())?;
            Ok(())
        }
        Format::Json => {
            let mut pages = Vec::new();
            let mut skip = skip;

            loop {
                ensure_page_capacity(pages.len())?;

                let page = client
                    .json()
                    .iterator_values(token, skip, page_size)
                    .await?;

                if !page.exhausted && page.objects.is_empty() {
                    return Err(Error::Protocol(
                        "the iterator returned an empty page without being exhausted".to_owned(),
                    ));
                }

                if page.exhausted || !all {
                    pages.push(page);
                    break;
                }

                pages.push(page);
                skip = 0;
            }

            if all {
                print_json(&pages)
            } else if let Some(page) = pages.first() {
                print_json(page)
            } else {
                Ok(())
            }
        }
    }
}

/// Deletes a lazy set iterator.
pub async fn delete_iterator(client: &EverythingClient, token: u64) -> Result<(), Error> {
    client.delete_iterator(token).await?;

    output::line("ok")?;

    Ok(())
}

/// Lists the known atom ids.
pub async fn known_atoms(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    limit: Option<usize>,
    all: bool,
) -> Result<(), Error> {
    let atoms = client.known_atoms().await?;
    let (rendered, note) = select_known_atoms(&atoms, format, raw, limit, all);

    if let Some(note) = note {
        eprintln!("{note}");
    }

    match rendered {
        KnownAtomsOutput::Json(atoms) => print_json(atoms),
        KnownAtomsOutput::Ids([]) => Ok(()),
        KnownAtomsOutput::Ids(atoms) => {
            output::line(&format_atom_ids(atoms))?;
            Ok(())
        }
    }
}

/// Prints the path of the served knowledge base.
pub async fn serving_path(client: &EverythingClient) -> Result<(), Error> {
    output::line(&client.serving_path().await?)?;

    Ok(())
}

/// Uploads a file or standard input and prints the resulting blob id.
pub async fn blob_put(client: &EverythingClient, file: &Path) -> Result<(), Error> {
    let bytes = read_blob_source(file)?;
    let id = client.put_blob(bytes).await?;

    output::line(&id.to_string())?;

    Ok(())
}

/// Downloads a blob to a file or to standard output.
///
/// The bytes are written unchanged; no newline is appended.
pub async fn blob_get(
    client: &EverythingClient,
    id: JsonBlobId,
    output_path: Option<&Path>,
) -> Result<(), Error> {
    let bytes = client.get_blob(id).await?;

    match output_path {
        Some(path) => {
            fs::write(path, bytes).map_err(|source| Error::WriteFile {
                path: path.to_owned(),
                source,
            })?;
        }
        None => output::write(&bytes)?,
    }

    Ok(())
}

/// Lists the stored blob ids.
pub async fn blob_list(client: &EverythingClient, format: Format, raw: bool) -> Result<(), Error> {
    let ids = client.blob_ids().await?;

    if raw || format == Format::Json {
        return print_json(&ids);
    }

    if ids.is_empty() {
        return Ok(());
    }

    output::line(&format_blob_ids(&ids))?;

    Ok(())
}

/// Collects unreferenced blobs, or reports them without deleting.
pub async fn collect_garbage(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    apply: bool,
) -> Result<(), Error> {
    let response = client.collect_garbage(!apply).await?;

    if raw || format == Format::Json {
        return print_json(&response);
    }

    output::line(&format_collect_garbage(&response))?;

    Ok(())
}

/// Validates the knowledge and prints the verdict.
pub async fn validate(
    client: &EverythingClient,
    format: Format,
    raw: bool,
    progress: bool,
) -> Result<(), Error> {
    let response = client
        .validate(|validated, total| {
            if progress {
                eprintln!("progress: {validated}/{total}");
            }
        })
        .await?;

    if raw || format == Format::Json {
        return print_json(&response);
    }

    output::line(&format_validation(&response)?)?;

    Ok(())
}

/// How `known-atoms` renders the selected atoms.
#[derive(Debug, PartialEq, Eq)]
enum KnownAtomsOutput<'a> {
    /// A JSON array: the raw backend response or JSON-mode output.
    Json(&'a [JsonAtom]),

    /// Truncated `@id` lines in DSL mode.
    Ids(&'a [JsonAtom]),
}

/// Selects and limits the atoms for `known-atoms`.
///
/// `--raw` in DSL mode prints the full backend array and ignores limits. JSON
/// mode always respects the limit; `--raw` has no additional effect there.
fn select_known_atoms<'a>(
    atoms: &'a [JsonAtom],
    format: Format,
    raw: bool,
    limit: Option<usize>,
    all: bool,
) -> (KnownAtomsOutput<'a>, Option<String>) {
    if raw && format == Format::Dsl {
        return (KnownAtomsOutput::Json(atoms), None);
    }

    let limit = if all {
        None
    } else {
        Some(limit.unwrap_or(DEFAULT_KNOWN_ATOMS_LIMIT))
    };
    let (shown, note) = truncate_atoms(atoms, limit);

    let rendered = match format {
        Format::Dsl => KnownAtomsOutput::Ids(shown),
        Format::Json => KnownAtomsOutput::Json(shown),
    };

    (rendered, note)
}

/// Renders an evaluation response in DSL mode.
fn format_evaluate(response: &DslEvaluateResponse) -> String {
    match response {
        DslEvaluateResponse::Object { object } => object.clone(),
        DslEvaluateResponse::Iterator { token } => format!("iterator {token}"),
    }
}

/// Renders a values response in DSL mode.
fn format_values(values: &DslValues) -> String {
    values.values.clone()
}

/// Renders an iterator page in DSL mode.
fn format_iterator_page(page: &DslIteratorPage) -> String {
    format!("{}\nexhausted: {}", page.objects, page.exhausted)
}

/// Renders atom ids as one `@id` line per atom.
fn format_atom_ids(atoms: &[JsonAtom]) -> String {
    atoms
        .iter()
        .map(|atom| format!("@{}", atom.0))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Renders a garbage collection result as a concise summary with ids.
fn format_collect_garbage(response: &JsonCollectGarbageResponse) -> String {
    let mut lines = vec![
        format!("dry run: {}", response.dry_run),
        format!("candidates: {}", response.candidates.len()),
        format!("removed: {}", response.removed.len()),
        format!("bytes freed: {}", response.bytes_freed),
        format!("skipped recent: {}", response.skipped_recent.len()),
    ];

    lines.extend(
        response
            .candidates
            .iter()
            .map(|id| format!("candidate {id}")),
    );
    lines.extend(
        response
            .skipped_recent
            .iter()
            .map(|id| format!("recent {id}")),
    );

    lines.join("\n")
}

/// Renders blob ids one per line.
fn format_blob_ids(ids: &[JsonBlobId]) -> String {
    ids.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Applies an optional limit and returns a note when the list was truncated.
fn truncate_atoms(atoms: &[JsonAtom], limit: Option<usize>) -> (&[JsonAtom], Option<String>) {
    let Some(limit) = limit else {
        return (atoms, None);
    };

    if atoms.len() <= limit {
        return (atoms, None);
    }

    (
        &atoms[..limit],
        Some(format!(
            "note: showing first {limit} atoms; pass --all for all"
        )),
    )
}

/// Renders a validation verdict in DSL mode.
fn format_validation(response: &JsonValidationResponse) -> Result<String, Error> {
    Ok(match response {
        JsonValidationResponse::Valid { statement_count } => {
            format!("valid: {statement_count} statements")
        }
        JsonValidationResponse::Invalid {
            statement_count,
            error,
        } => format!(
            "invalid: {statement_count} statements\n{}",
            serde_json::to_string_pretty(error)?
        ),
    })
}

/// Returns whether a DSL iterator page has no values.
fn page_is_empty(page: &DslIteratorPage) -> bool {
    page.objects.trim() == "⟨⟩"
}

/// Returns an error when the hard page cap has been reached.
fn ensure_page_capacity(fetched: usize) -> Result<(), Error> {
    if fetched >= MAX_ITERATOR_PAGES {
        return Err(Error::Protocol(format!(
            "the iterator exceeded the {MAX_ITERATOR_PAGES} page limit"
        )));
    }

    Ok(())
}

/// Resolves the input of an endpoint command from the process arguments.
fn resolve_args(args: &InputArgs) -> Result<String, Error> {
    let mut stdin = io::stdin().lock();

    resolve_input(args.input.as_deref(), args.file.as_deref(), &mut stdin)
}

/// Reads a blob source as bytes, treating `-` as standard input.
fn read_blob_source(path: &Path) -> Result<Vec<u8>, Error> {
    if path == Path::new("-") {
        let mut bytes = Vec::new();
        io::stdin()
            .lock()
            .read_to_end(&mut bytes)
            .map_err(Error::ReadStdin)?;

        return Ok(bytes);
    }

    fs::read(path).map_err(|source| Error::ReadFile {
        path: path.to_owned(),
        source,
    })
}

/// Parses a JSON input document.
fn parse_json<T: serde::de::DeserializeOwned>(source: &str) -> Result<T, Error> {
    serde_json::from_str(source).map_err(Error::Json)
}

/// Prints a value as pretty JSON.
fn print_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<(), Error> {
    output::line(&serde_json::to_string_pretty(value)?)?;

    Ok(())
}
