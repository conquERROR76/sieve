mod engine;
mod linux_net;
mod web_server;

use engine::Engine;
use sieve_core::paths::AppPaths;
use std::{env, fs, io, sync::Arc};
use tokio::{
    net::TcpListener,
    signal::unix::{signal, SignalKind},
};

#[derive(Debug)]
pub struct Options {
    web: u16,
    dns: u16,
    proxy: u16,
    system: bool,
    action: String,
    domain: String,
}
impl Options {
    fn https(&self) -> u16 {
        if self.system {
            443
        } else {
            18443
        }
    }
    fn http(&self) -> u16 {
        if self.system {
            80
        } else {
            18081
        }
    }
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut opt = Self {
            web: 18090,
            dns: 15353,
            proxy: 18080,
            system: false,
            action: String::new(),
            domain: String::new(),
        };
        let mut args = args.into_iter();
        let mut dns = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--web-port" | "--dns-port" | "--proxy-port" => {
                    let port = args
                        .next()
                        .ok_or("Missing port")?
                        .parse::<u16>()
                        .map_err(|_| "Invalid port")?;
                    match arg.as_str() {
                        "--web-port" => opt.web = port,
                        "--proxy-port" => opt.proxy = port,
                        _ => {
                            dns = true;
                            opt.dns = port
                        }
                    }
                }
                "--system-dns" => opt.system = true,
                "--run"
                | "--version"
                | "--health-check"
                | "--ping-doh"
                | "--status"
                | "--test"
                | "--install-service"
                | "--uninstall-service"
                | "--restore-dns"
                | "--help"
                | "-h" => {
                    if !opt.action.is_empty() {
                        return Err("Choose one action".into());
                    }
                    if arg == "--test" {
                        opt.domain = args.next().ok_or("Missing domain")?
                    }
                    opt.action = arg
                }
                _ => return Err(format!("Unknown option {arg}")),
            }
        }
        if opt.system {
            if dns && opt.dns != 53 {
                return Err("--system-dns requires port 53".into());
            }
            opt.dns = 53
        }
        let mut ports = [opt.web, opt.dns, opt.proxy, opt.http(), opt.https()];
        ports.sort();
        if ports[0] == 0 || ports.windows(2).any(|p| p[0] == p[1]) || opt.proxy < 1024 {
            return Err("Invalid or conflicting ports".into());
        }
        Ok(opt)
    }
}

fn data_dir() -> io::Result<()> {
    unsafe {
        libc::umask(0o077);
    }
    if linux_net::root() {
        env::set_var("SIEVE_DATA_DIR", "/var/lib/sieve-root")
    } else if env::var_os("SIEVE_DATA_DIR").is_none() {
        let base = env::var_os("XDG_STATE_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                env::var_os("HOME").map(|p| std::path::PathBuf::from(p).join(".local/state"))
            })
            .ok_or(io::Error::other("HOME not set"))?;
        env::set_var("SIEVE_DATA_DIR", base.join("sieve"))
    }
    AppPaths::get().ensure_data_dir()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let o = Options::parse(env::args().skip(1))?;
    match o.action.as_str() {
        "--version" => {
            println!("Sieve Linux v{}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "--help" | "-h" => {
            println!("sieve-linux [--run] [--web-port 18090] [--dns-port 15353] [--proxy-port 18080] [--system-dns]\n--status | --health-check | --ping-doh | --test DOMAIN | --install-service | --uninstall-service | --restore-dns | --version");
            return Ok(());
        }
        "--install-service" | "--uninstall-service" => {
            return Ok(linux_net::service(o.action == "--install-service")?)
        }
        "--restore-dns" => return Ok(linux_net::dns(false)?),
        "--status" => return Ok(web_server::status(o.web).await?),
        _ => (),
    }
    if o.system && !linux_net::root() {
        return Err("--system-dns requires root".into());
    }
    data_dir()?;
    let e = Arc::new(Engine::new(o)?);
    let o = &e.opts;
    let result = match o.action.as_str() {
        "--health-check" => Some(serde_json::json!(
            sieve_core::diagnostics::run_health_scan(&e.doh).await
        )),
        "--test" => Some(serde_json::json!(e.sni.test_domain(&o.domain).await)),
        "--ping-doh" => Some(serde_json::json!(e.doh.ping_all_providers().await)),
        _ => None,
    };
    if let Some(r) = result {
        println!("{}", serde_json::to_string_pretty(&r)?);
        return Ok(());
    }
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let listener = TcpListener::bind(("127.0.0.1", o.web)).await?;
    let token = fs::read_to_string("/proc/sys/kernel/random/uuid")?
        .trim()
        .to_owned();
    let key = AppPaths::get()
        .data_dir
        .join(format!("panel-{}.key", o.web));
    sieve_core::paths::atomic_write_string(&key, &token)?;
    if o.system {
        // Recover any stale /etc/resolv.conf.sieve-backup left by a prior SIGKILL/crash.
        let _ = linux_net::dns(false);
    }
    if !e.is_user_stopped().await {
        e.start().await?;
    }
    println!(
        "http://127.0.0.1:{}/   key: {}\nPAC http://127.0.0.1:{}/sieve.pac",
        o.web,
        key.display(),
        o.proxy
    );
    let outcome = tokio::select! {
        r=web_server::serve(listener,e.clone(),token)=>r,
        _=term.recv()=>Ok(()),
        _=interrupt.recv()=>Ok(()),
    };
    e.shutdown().await?;
    outcome?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Result<Options, String> {
        Options::parse(s.split_whitespace().map(str::to_owned))
    }
    #[test]
    fn defaults() {
        let o = parse("").unwrap();
        assert_eq!((o.web, o.dns, o.proxy), (18090, 15353, 18080));
        assert!(!o.system)
    }
    #[test]
    fn root_ports() {
        let o = parse("--system-dns").unwrap();
        assert_eq!((o.dns, o.http(), o.https()), (53, 80, 443));
        assert!(parse("--system-dns --dns-port 5300").is_err())
    }
    #[test]
    fn rejects_invalid_args() {
        for arg in [
            "--test",
            "--dns-port 0",
            "--web-port 18080",
            "--proxy-port 99999",
            "--run --status",
            "--wat",
        ] {
            assert!(parse(arg).is_err())
        }
    }
}
