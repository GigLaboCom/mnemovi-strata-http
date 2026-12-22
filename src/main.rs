//! An OpenAI-compatible HTTP server over `strata --serve`.
//!
//! ```text
//! strata-http --config strata.run.json [--bind 127.0.0.1:8090]
//! strata-http access add anna --file access.json
//! strata-http update --check
//! ```
//!
//! The server is `basalt-http`'s; here is what Strata does otherwise: its
//! model is a pack of files with the tokenizer in a folder (`pack.rs`), it
//! takes every prompt as token ids, and its pictures are read by a program
//! beside it, `strata-vision`, which the configuration names as `reader`.

mod pack;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use basalt_http::access::{self, AccessCommand, Net};
use basalt_http::{serve, Mode, Options, Program, RunConfig, UpdateCommand};
use clap::Parser;

const PROGRAM: Program = Program { name: "strata-http", version: env!("CARGO_PKG_VERSION") };

#[derive(Parser)]
#[command(about, subcommand_negates_reqs = true)]
struct Arguments {
    #[command(subcommand)]
    command: Option<Command>,
    /// The engine's run configuration: exe, args, cwd, env, tokenizer, reader, model_name.
    #[arg(long, env = "STRATA_HTTP_CONFIG", required = true)]
    config: Option<PathBuf>,
    /// Where to listen. Any address but loopback needs an API key.
    #[arg(long, env = "STRATA_HTTP_BIND", default_value = "127.0.0.1:8090")]
    bind: SocketAddr,
    /// What a client sends as `Authorization: Bearer …`. From the environment
    /// only: a command line is read by every user of the machine.
    #[arg(skip = std::env::var("STRATA_HTTP_API_KEY").ok().filter(|key| !key.is_empty()))]
    api_key: Option<String>,
    /// Who may use it: people and the hashes of their tokens, made with
    /// `access add`. Read again when it changes.
    #[arg(long, env = "STRATA_HTTP_ACCESS")]
    access: Option<PathBuf>,
    /// The only addresses requests are taken from, as 10.0.0.7 or
    /// 192.168.1.0/24 or fd00::/8, comma-separated. Loopback always is.
    #[arg(long, env = "STRATA_HTTP_ALLOW", value_delimiter = ',')]
    allow: Vec<Net>,
    /// How many requests may wait; one more is answered 503.
    #[arg(long, env = "STRATA_HTTP_QUEUE", default_value_t = 16, value_parser = clap::value_parser!(u16).range(1..))]
    queue: u16,
    /// How many seconds a request may wait for the ones before it, then 503.
    #[arg(long, env = "STRATA_HTTP_QUEUE_WAIT", default_value_t = 120)]
    queue_wait: u64,
    /// Start without the model. `POST /v1/load` loads it, or the first request.
    #[arg(long, env = "STRATA_HTTP_UNLOADED")]
    unloaded: bool,
    /// Stop when standard input closes, for a program that starts this one.
    #[arg(long)]
    until_stdin_closes: bool,
    /// What to do about a newer version. Nothing with --until-stdin-closes.
    #[arg(long, env = "STRATA_HTTP_UPDATE", value_enum, default_value_t = Mode::Auto)]
    update: Mode,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Who may use the server: a token for each person, in the file of --access.
    #[command(subcommand)]
    Access(AccessCommand),
    /// Install a newer version, if there is one.
    Update(UpdateCommand),
}

fn main() -> ExitCode {
    basalt_http::run(PROGRAM, start)
}

async fn start(arguments: Arguments) -> Result<ExitCode> {
    match arguments.command {
        Some(Command::Access(command)) => {
            access::command(command, arguments.bind.port(), &mut std::io::stdout())?;
            return Ok(ExitCode::SUCCESS);
        }
        Some(Command::Update(command)) => return Ok(basalt_http::update(PROGRAM, command).await),
        None => {}
    }
    basalt_http::begin(PROGRAM).await;
    let config = RunConfig::load(&arguments.config.context("--config is needed")?)?;
    let tokenizer = config.tokenizer.as_deref().context("the configuration names no tokenizer folder")?;
    // The engine places a picture's rows only when started with --vision,
    // which also keeps room on the card for the reader.
    let vision = config.reader.is_some();
    ensure!(!vision || config.vision(), "the configuration names a picture reader: the engine's args need --vision");
    if config.vision() && !vision {
        tracing::warn!("the engine is started with --vision but no picture reader is named: pictures are refused");
    }
    let model = pack::read(&config.path(tokenizer), vision)?;
    let options = Options {
        bind: arguments.bind,
        api_key: arguments.api_key,
        access: arguments.access,
        allow: arguments.allow,
        queue: arguments.queue.into(),
        queue_wait: Duration::from_secs(arguments.queue_wait),
        unloaded: arguments.unloaded,
        until_stdin_closes: arguments.until_stdin_closes,
        update: arguments.update,
    };
    serve(PROGRAM, config, model, options).await
}
