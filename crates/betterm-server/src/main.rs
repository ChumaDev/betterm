#![forbid(unsafe_code)]
//! Binary entry point for betterm-server.
//!
//! Listens on the address in `BETTERM_LISTEN`, or on `127.0.0.1:8080` when the
//! variable is unset. The value must be an IP address and a port. A
//! non-loopback address needs TLS, or `BETTERM_ALLOW_INSECURE_HTTP=1`. See
//! `betterm_server::bind`.

use std::net::SocketAddr;
use std::process::ExitCode;

use betterm_server::bind::{BindMode, INSECURE_HTTP_ENV, check_bind_address};
use betterm_server::router;
use tokio::net::TcpListener;

const DEFAULT_LISTEN: &str = "127.0.0.1:8080";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let listen = std::env::var("BETTERM_LISTEN").unwrap_or_else(|_| DEFAULT_LISTEN.to_owned());
    let addr: SocketAddr = listen.parse()?;
    let insecure_allowed = std::env::var(INSECURE_HTTP_ENV).is_ok_and(|value| value == "1");

    // TLS support is not implemented yet, so TLS is never configured here.
    let mode = check_bind_address(addr, false, insecure_allowed)?;
    if mode == BindMode::InsecureHttp {
        eprintln!(
            "warning: {INSECURE_HTTP_ENV}=1 is set; serving plain HTTP on a non-loopback address"
        );
    }

    let listener = TcpListener::bind(addr).await?;
    println!("betterm-server listening on {addr}");
    axum::serve(listener, router()).await?;
    Ok(())
}
