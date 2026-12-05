use std::{
    io::Write,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    process::ExitCode,
};

use axum::http::{Method, header};
use everything_db::PersistentKnowledge;
use everything_server::{
    BaseKnowledge, DEFAULT_MAX_BLOB_SIZE, KnowledgeServer, ServerOptions, recovery_warning,
    seed_base_knowledge,
};
use tower_http::cors::{Any, CorsLayer};

const DEFAULT_PORT: u16 = 3000;

const USAGE: &str = "\
Usage: knowledge_server <PATH> [--port <PORT>] [--bind <IP>] [--create] [--base | --base-with-names]

Serve an Everything knowledge base over the HTTP API.

Positional argument:
  <PATH>          Path to the knowledge base file.

Options:
  --port <PORT>   Port to listen on (default: 3000; 0 assigns an OS port).
  --bind <IP>     IP address to bind to (default: 127.0.0.1).
  --create        Create the knowledge base file if it does not exist.
  --base          Seed the base knowledge when creating or opening an empty
                  knowledge base. Implies --create.
  --base-with-names
                  Seed the base knowledge with names, a superset of --base,
                  when creating or opening an empty knowledge base. Implies
                  --create.
  -h, --help      Show this help.
";

enum Command {
    Help,
    Serve(Options),
}

struct Options {
    path: PathBuf,
    port: u16,
    bind: IpAddr,
    create: bool,
    base: Option<BaseKnowledge>,
}

/// The CORS policy of the headless server.
///
/// The server has no authentication and binds to localhost by default. Any
/// origin is allowed so that browser clients, including the desktop app's
/// webview, can connect to every deployed server without per-deployment
/// configuration. A deployment exposed beyond localhost should sit behind a
/// proxy that restricts origins.
fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::HEAD])
        .allow_headers([header::CONTENT_TYPE, header::CONTENT_LENGTH, header::RANGE])
        .expose_headers([header::ETAG, header::ACCEPT_RANGES, header::CONTENT_RANGE])
        .allow_origin(Any)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let command = match parse_args(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("knowledge_server: {message}");
            eprintln!();
            eprint!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    let options = match command {
        Command::Help => {
            print!("{USAGE}");
            let _ = std::io::stdout().flush();
            return ExitCode::SUCCESS;
        }
        Command::Serve(options) => options,
    };

    match serve(options).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("knowledge_server: {error}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut path = None;
    let mut port = DEFAULT_PORT;
    let mut bind = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut create = false;
    let mut base = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--port" => {
                let value = args
                    .next()
                    .ok_or_else(|| String::from("missing value for --port"))?;
                port = value
                    .parse()
                    .map_err(|_| format!("invalid port: {value:?}"))?;
            }
            "--bind" => {
                let value = args
                    .next()
                    .ok_or_else(|| String::from("missing value for --bind"))?;
                bind = value
                    .parse()
                    .map_err(|_| format!("invalid bind address: {value:?}"))?;
            }
            "--create" => create = true,
            "--base" => set_base(&mut base, BaseKnowledge::Base)?,
            "--base-with-names" => set_base(&mut base, BaseKnowledge::WithNames)?,
            _ if arg.starts_with('-') => {
                return Err(format!("unknown option: {arg}"));
            }
            _ => {
                if path.is_some() {
                    return Err(format!("unexpected argument: {arg}"));
                }
                path = Some(PathBuf::from(arg));
            }
        }
    }

    let path = path.ok_or_else(|| String::from("missing <PATH>"))?;
    let create = create || base.is_some();

    Ok(Command::Serve(Options {
        path,
        port,
        bind,
        create,
        base,
    }))
}

/// Sets the base knowledge to seed, rejecting a second base option.
fn set_base(base: &mut Option<BaseKnowledge>, value: BaseKnowledge) -> Result<(), String> {
    if base.is_some() {
        return Err(String::from(
            "--base and --base-with-names are mutually exclusive",
        ));
    }

    *base = Some(value);
    Ok(())
}

async fn serve(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let Options {
        path,
        port,
        bind,
        create,
        base,
    } = options;

    // Opening (and possibly seeding) the knowledge base is blocking I/O.
    let knowledge = tokio::task::spawn_blocking(move || {
        let mut knowledge = PersistentKnowledge::load(&path, create)?;
        if let Some(base) = base {
            seed_base_knowledge(&mut knowledge, base)?;
        }
        Ok::<_, everything_db::Error>(knowledge)
    })
    .await
    .map_err(std::io::Error::other)??;

    if let Some(warning) = recovery_warning(&knowledge) {
        eprintln!("{warning}");
    }

    let server = KnowledgeServer::serve(
        knowledge,
        ServerOptions {
            bind_address: SocketAddr::new(bind, port),
            cors: cors_layer(),
            max_blob_size: DEFAULT_MAX_BLOB_SIZE,
        },
    )
    .await?;

    let address = SocketAddr::new(bind, server.port());
    let served_path = server.path().await;
    println!("Serving \"{}\" at http://{address}", served_path.display());
    std::io::stdout().flush()?;

    tokio::signal::ctrl_c().await?;
    server.shutdown().await?;
    println!("Stopped.");
    std::io::stdout().flush()?;

    Ok(())
}
