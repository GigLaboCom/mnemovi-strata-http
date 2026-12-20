//! An OpenAI-compatible HTTP server over `strata --serve`.
//!
//! ```text
//! strata-http --config strata.run.json [--bind 127.0.0.1:8090]
//! ```
//!
//! The server is `basalt-http`'s; here is what Strata does otherwise: its
//! model is a pack of files with the tokenizer in a folder (`pack.rs`), it
//! takes every prompt as token ids, and its pictures are read by a program
//! beside it, `strata-vision`, which the configuration names as `reader`.

mod pack;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use basalt_http::{serve, Options, RunConfig};
use clap::Parser;

#[derive(Parser)]
#[command(version, about)]
struct Arguments {
    /// The engine's run configuration: exe, args, cwd, env, tokenizer, reader, model_name.
    #[arg(long, env = "STRATA_HTTP_CONFIG")]
    config: PathBuf,
    /// Where to listen. Any address but loopback needs an API key.
    #[arg(long, env = "STRATA_HTTP_BIND", default_value = "127.0.0.1:8090")]
    bind: SocketAddr,
    /// What a client sends as `Authorization: Bearer …`. From the environment
    /// only: a command line is read by every user of the machine.
    #[arg(skip = std::env::var("STRATA_HTTP_API_KEY").ok().filter(|key| !key.is_empty()))]
    api_key: Option<String>,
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
}

#[tokio::main]
async fn main() -> Result<()> {
    let arguments = Arguments::parse();
    basalt_http::log();
    let config = RunConfig::load(&arguments.config)?;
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
        queue: arguments.queue.into(),
        queue_wait: Duration::from_secs(arguments.queue_wait),
        unloaded: arguments.unloaded,
        until_stdin_closes: arguments.until_stdin_closes,
    };
    serve("strata-http", config, model, options).await
}
