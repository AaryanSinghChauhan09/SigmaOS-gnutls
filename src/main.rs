//! gnutls-cli / gnutls-serv — TLS client/server CLI.

use sigmaos_gnutls::{cert_info, run, Role};
use std::env;
use std::ffi::OsString;
use std::process::ExitCode;

const USAGE: &str = "usage: gnutls-cli [--insecure] [--port N] HOST [PORT]\n       gnutls-serv [--port N] [--x509certfile F] [--x509keyfile F]\n       gnutls-cli --print-cert HOST";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let argv0 = env::args().next().unwrap_or_default();
    let base = std::path::Path::new(&argv0)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let role = if base.contains("serv") {
        Role::Server
    } else if base.contains("certtool") || base.contains("cert") {
        Role::Certtool
    } else {
        Role::Client
    };
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    // --print-cert: show peer cert then exit
    if role == Role::Client && args.iter().any(|a| a == "--print-cert" || a == "-a") {
        let positional: Vec<String> = args
            .iter()
            .filter_map(|a| {
                let s = a.to_string_lossy();
                if s.starts_with('-') {
                    None
                } else {
                    Some(s.to_string())
                }
            })
            .collect();
        if let Some(host) = positional.first() {
            let port = positional
                .get(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(443);
            match cert_info(host, port) {
                Some(info) => {
                    println!("{info}");
                    return ExitCode::SUCCESS;
                }
                None => {
                    eprintln!("gnutls-cli: cannot reach {host}:{port}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    match run(role, &args) {
        Ok(st) => {
            if st.success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("gnutls: {e}");
            ExitCode::FAILURE
        }
    }
}
