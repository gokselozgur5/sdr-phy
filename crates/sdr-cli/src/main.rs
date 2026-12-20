//! Command-line entry point for offline SDR tooling.

#![forbid(unsafe_code)]

use std::io::{self, Write};

fn main() {
    let owned: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = owned.iter().map(String::as_str).collect();
    match sdr_cli::ber::run_cli(&args) {
        Ok(bytes) => {
            if io::stdout().write_all(&bytes).is_err() {
                std::process::exit(1);
            }
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error:?}");
            std::process::exit(1);
        }
    }
}
