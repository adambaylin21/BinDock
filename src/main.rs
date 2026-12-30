//! BinDock — lightweight manager for binary mini-apps.
//! Modes: init | panel | agent | demo-app
mod agent;
mod common;
mod db;
mod manifest;
mod pack;
mod panel;

use common::*;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const HELP: &str = concat!("bindock ", env!("CARGO_PKG_VERSION"), " — binary mini-app manager

USAGE:
  bindock --help | -h
  bindock --version | -V
  bindock init     [--home DIR]
  bindock panel    [--home DIR] [--listen 127.0.0.1:10099]
  bindock agent    [--home DIR] [--backend process|systemd] [--unit-dir DIR]
  bindock demo-app                     (serves /health and / on $PORT)

Quickstart: run bindock init, then bindock panel and bindock agent in separate terminals.
BINDOCK_HOME defaults to ./bindock-data. --home overrides it.
BINDOCK_SOCKET_USER and BINDOCK_SOCKET_GROUP select the agent socket owner and group.
Exit codes: 0 success, 1 runtime error, 2 usage error.
First run (init or panel) creates master key + admin token (printed once,
also written to <home>/admin-token.txt with mode 0600).");

fn usage() -> ! {
    eprintln!("{HELP}");
    std::process::exit(2);
}

struct Args { home: PathBuf, listen: String, backend: String, unit_dir: PathBuf }
fn parse_args(rest: &[String]) -> Args {
    let mut a = Args {
        home: std::env::var("BINDOCK_HOME").map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./bindock-data")),
        listen: "127.0.0.1:10099".into(),
        backend: "process".into(),
        unit_dir: PathBuf::from("/etc/systemd/system"),
    };
    let mut i = 0;
    while i < rest.len() {
        let (flag, val) = (rest[i].as_str(), rest.get(i + 1));
        match flag {
            "--home" => a.home = PathBuf::from(val.unwrap_or_else(|| usage())),
            "--listen" => a.listen = val.unwrap_or_else(|| usage()).clone(),
            "--backend" => a.backend = val.unwrap_or_else(|| usage()).clone(),
            "--unit-dir" => a.unit_dir = PathBuf::from(val.unwrap_or_else(|| usage())),
            other => { eprintln!("unknown argument: {other}"); usage(); }
        }
        i += 2;
    }
    a
}

/// Create home dirs, master key, DB schema, admin token if missing.
/// Returns (master_key, newly_created_admin_token).
fn ensure_init(layout: &Layout) -> Result<([u8; 32], Option<String>), String> {
    for d in [&layout.home, &layout.staging(), &layout.home.join("apps")] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let master_key: [u8; 32] = if layout.master_key().exists() {
        let bytes = std::fs::read(layout.master_key()).map_err(|e| e.to_string())?;
        bytes.try_into().map_err(|_| "master.key must be 32 bytes".to_string())?
    } else {
        let key: [u8; 32] = random_bytes(32).try_into().unwrap();
        write_0600(&layout.master_key(), &key).map_err(|e| e.to_string())?;
        key
    };
    let db = db::Db::open(layout)?;
    let new_token = if db.meta_get("admin_token_hash")?.is_none() {
        let token = new_token("bd_admin");
        db.meta_set("admin_token_hash", &sha256_hex(token.as_bytes()))?;
        write_0600(&layout.admin_token_file(), format!("{token}\n").as_bytes())
            .map_err(|e| e.to_string())?;
        Some(token)
    } else { None };
    Ok((master_key, new_token))
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let Some(mode) = argv.get(1).map(|s| s.as_str()) else { usage() };
    match mode {
        "--help" | "-h" if argv.len() == 2 => println!("{HELP}"),
        "--version" | "-V" if argv.len() == 2 => println!("bindock {}", env!("CARGO_PKG_VERSION")),
        "demo-app" if argv.len() == 2 => demo_app(),
        "demo-app" | "--help" | "-h" | "--version" | "-V" => {
            eprintln!("unexpected argument: {}", argv[2]);
            usage();
        }
        "init" | "panel" | "agent" => {
            // Panel/init create secrets, SQLite DB and staging under this umask.
            if mode == "init" || mode == "panel" {
                unsafe { libc::umask(0o077); }
            }
            let args = parse_args(&argv[2..]);
            let layout = Layout::new(args.home);
            let result = match mode {
                "init" => ensure_init(&layout).map(|(_, token)| {
                    println!("bindock home ready: {}", layout.home.display());
                    match token {
                        Some(t) => println!("admin token (shown once, also in admin-token.txt):\n{t}"),
                        None => println!("already initialized; admin token unchanged"),
                    }
                }),
                "agent" => {
                    let backend = match args.backend.as_str() {
                        "process" => Ok(agent::Backend::Process),
                        "systemd" => Ok(agent::Backend::Systemd),
                        other => Err(format!("unknown backend {other} (process|systemd)")),
                    };
                    match backend {
                        Ok(b) => agent::run_agent(layout, b, args.unit_dir),
                        Err(e) => Err(e),
                    }
                }
                _ => run_panel(layout, &args.listen),
            };
            if let Err(e) = result {
                eprintln!("bindock {mode}: {e}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("unknown command or option: {mode}");
            usage();
        }
    }
}

#[tokio::main]
async fn run_panel(layout: Layout, listen: &str) -> Result<(), String> {
    let (master_key, new_token) = ensure_init(&layout)?;
    if let Some(t) = new_token {
        println!("admin token (shown once, also in admin-token.txt):\n{t}");
    }
    let state = Arc::new(panel::PanelState {
        db: Mutex::new(db::Db::open(&layout)?),
        layout,
        master_key,
        app_locks: Mutex::new(std::collections::HashMap::new()),
        cpu_cache: Mutex::new(None),
        open_tickets: Mutex::new(std::collections::HashMap::new()),
    });
    let listener = tokio::net::TcpListener::bind(listen).await
        .map_err(|e| format!("bind {listen}: {e}"))?;
    println!("bindock panel listening on http://{listen}");
    axum::serve(listener, panel::router(state)).await.map_err(|e| e.to_string())
}

/// Tiny demo managed app: GET /health, GET / on $PORT.
fn demo_app() {
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(18080);
    let name = std::env::var("APP_NAME").unwrap_or_else(|_| "demo".into());
    let version = std::env::var("BINDOCK_VERSION").unwrap_or_else(|_| "dev".into());
    let listener = std::net::TcpListener::bind((host.as_str(), port))
        .unwrap_or_else(|e| panic!("demo-app bind {host}:{port}: {e}"));
    println!("demo-app {name} {version} listening on {host}:{port}");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let (name, version) = (name.clone(), version.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req.split_whitespace().nth(1).unwrap_or("/");
            let (status, body) = if path == "/health" {
                ("200 OK", format!("{{\"ok\":true,\"app\":\"{name}\",\"version\":\"{version}\"}}"))
            } else if path == "/" {
                ("200 OK", format!("hello from {name} {version}\n"))
            } else {
                ("404 Not Found", "not found\n".to_string())
            };
            let _ = write!(stream,
                "HTTP/1.0 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
                body.len());
        });
    }
}
