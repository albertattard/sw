mod cli;
mod commands;
mod runbook;

use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    install_tls_provider();
    commands::run(cli::Cli::parse())
}

// Retain ring for Linux compiler portability; it does not support post-quantum TLS.
#[allow(deprecated)]
fn install_tls_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}
