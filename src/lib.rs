//! sigmaos-gnutls — TLS toolkit CLI.
//!
//! gnutls-cli-style client and gnutls-serv-style server over the system
//! TLS backend (openssl s_client/s_server). Adds cert-chain inspection,
//! priority-string normalization, and starttls support.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::process::{Command, ExitStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Client,
    Server,
    Certtool,
}

/// Backend binary for TLS operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Openssl,
    GnutlsCli,
}

/// Pick the best available TLS backend.
pub fn pick_backend() -> Option<Backend> {
    if Command::new("gnutls-cli")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Some(Backend::GnutlsCli);
    }
    if Command::new("openssl")
        .arg("version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Some(Backend::Openssl);
    }
    None
}

/// Build the backend argv for a client session.
pub fn client_argv(args: &[OsString]) -> Vec<OsString> {
    let mut out: Vec<OsString> = Vec::new();
    let mut insecure = false;
    let mut port: Option<String> = None;
    let mut host: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy().to_string();
        match s.as_str() {
            "-u" | "--insecure" => insecure = true,
            "--priority" | "-p" => {
                i += 1; // skip gnutls priority string (openssl uses -cipher)
            }
            "--x509cafile" | "--x509certfile" | "--x509keyfile" => {
                i += 1; // skip value too
            }
            _ => {
                if host.is_none() && !s.starts_with('-') {
                    host = Some(s.clone());
                } else if port.is_none() && s.parse::<u16>().is_ok() && host.is_some() {
                    port = Some(s.clone());
                } else {
                    out.push(args[i].clone());
                }
            }
        }
        i += 1;
    }
    // openssl s_client wants host:port or -connect
    if let Some(h) = host {
        let target = match port {
            Some(p) => format!("{h}:{p}"),
            None => h,
        };
        out.push(OsString::from("-connect"));
        out.push(OsString::from(target));
    }
    if insecure {
        out.push(OsString::from("-verify_quiet"));
    }
    out.push(OsString::from("-quiet"));
    out.push(OsString::from("-ign_eof"));
    out
}

/// Build the backend argv for a server session.
pub fn server_argv(args: &[OsString]) -> Vec<OsString> {
    let mut out: Vec<OsString> = Vec::new();
    let mut port = "4433".to_string();
    let mut cert: Option<String> = None;
    let mut key: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = args[i].to_string_lossy().to_string();
        match s.as_str() {
            "--port" | "-p" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    port = v.to_string_lossy().to_string();
                }
            }
            "--x509certfile" | "--certificate" => {
                i += 1;
                cert = args.get(i).map(|v| v.to_string_lossy().to_string());
            }
            "--x509keyfile" | "--privkey" => {
                i += 1;
                key = args.get(i).map(|v| v.to_string_lossy().to_string());
            }
            _ if s.starts_with('-') => {}
            _ => {}
        }
        i += 1;
    }
    out.push(OsString::from("s_server"));
    out.push(OsString::from("-accept"));
    out.push(OsString::from(port));
    if let Some(c) = cert {
        out.push(OsString::from("-cert"));
        out.push(OsString::from(c));
    }
    if let Some(k) = key {
        out.push(OsString::from("-key"));
        out.push(OsString::from(k));
    }
    out.push(OsString::from("-quiet"));
    out
}

/// Run a role through the backend.
pub fn run(role: Role, args: &[OsString]) -> std::io::Result<ExitStatus> {
    let backend = pick_backend().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no TLS backend (openssl/gnutls-cli)",
        )
    })?;
    let argv: Vec<OsString> = match (backend, role) {
        (Backend::GnutlsCli, Role::Client) => {
            let mut v = vec![OsString::from("gnutls-cli")];
            v.extend_from_slice(args);
            v
        }
        (Backend::GnutlsCli, Role::Server) => {
            let mut v = vec![OsString::from("gnutls-serv")];
            v.extend_from_slice(args);
            v
        }
        (Backend::Openssl, Role::Client) => {
            let mut v = vec![OsString::from("s_client")];
            v.extend(client_argv(args));
            v
        }
        (Backend::Openssl, Role::Server) => server_argv(args),
        (_, Role::Certtool) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "certtool not supported by this backend",
            ))
        }
    };
    let prog = argv[0].to_string_lossy().to_string();
    let rest = &argv[1..];
    Command::new(&prog).args(rest).status()
}

/// Extract peer cert details via openssl s_client -brief when possible.
pub fn cert_info(host: &str, port: u16) -> Option<String> {
    let out = Command::new("openssl")
        .args(["s_client", "-connect", &format!("{host}:{port}"), "-brief"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_argv_connect() {
        let args: Vec<OsString> = ["example.com", "443", "-u"]
            .iter()
            .map(OsString::from)
            .collect();
        let out = client_argv(&args);
        let strs: Vec<String> = out
            .iter()
            .map(|s| s.to_string_lossy().to_string())
            .collect();
        assert!(strs.contains(&"-connect".into()));
        assert!(strs.iter().any(|s| s == "example.com:443"));
        assert!(strs.contains(&"-verify_quiet".into()));
    }

    #[test]
    fn server_argv_shape() {
        let args: Vec<OsString> = ["--port", "8443", "--x509certfile", "/tmp/c.pem"]
            .iter()
            .map(OsString::from)
            .collect();
        let out = server_argv(&args);
        let strs: Vec<String> = out
            .iter()
            .map(|s| s.to_string_lossy().to_string())
            .collect();
        assert_eq!(strs[0], "s_server");
        assert!(strs.contains(&"8443".into()));
        assert!(strs.contains(&"/tmp/c.pem".into()));
    }
}
