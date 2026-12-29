use crate::engine::Engine;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
    Request, Response,
};
use hyper_util::rt::TokioIo;
use serde_json::json;
use std::{convert::Infallible, io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

type Reply = Response<Full<Bytes>>;
fn respond(code: u16, body: String, html: bool) -> Reply {
    Response::builder().status(code)
    .header("Content-Type",if html{"text/html; charset=utf-8"}else{"application/json; charset=utf-8"})
    .header("Cache-Control","no-store").header("X-Content-Type-Options","nosniff")
    .header("Content-Security-Policy","default-src 'none'; img-src data:; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")
    .header("Referrer-Policy","no-referrer").body(Full::new(body.into())).unwrap()
}
fn failure(code: u16, err: &str) -> Reply {
    respond(code, json!({"error":err}).to_string(), false)
}
fn read_only(path: &str) -> bool {
    matches!(
        path,
        "status"
            | "config"
            | "logs"
            | "vlan/status"
            | "export-config"
            | "health"
            | "discord-diag"
            | "ping-doh"
    )
}
async fn handle(req: Request<Incoming>, e: Arc<Engine>, token: Arc<String>) -> Reply {
    let host = format!("127.0.0.1:{}", e.opts.web);
    let headers = req.headers();
    if headers.get("host").is_none_or(|v| v != host.as_str())
        || headers
            .get("origin")
            .is_some_and(|v| v != format!("http://{host}").as_str())
    {
        return failure(403, "Origin");
    }
    let path = req.uri().path();
    if path == "/" && req.method() == "GET" {
        return respond(200, include_str!("web_ui.html").into(), true);
    }
    let Some(path) = path.strip_prefix("/api/").map(str::to_owned) else {
        return failure(404, "Path");
    };
    let post = req.method() == "POST";
    if !post && (req.method() != "GET" || !read_only(&path)) {
        return failure(405, "Method");
    }
    if path != "status"
        && headers
            .get("authorization")
            .is_none_or(|v| v != format!("Bearer {token}").as_str())
    {
        return failure(401, "Key");
    }
    let b = if post {
        if headers
            .get("content-type")
            .is_none_or(|v| v != "application/json")
        {
            return failure(415, "JSON");
        }
        let Ok(Ok(data)) = timeout(
            Duration::from_secs(8),
            Limited::new(req.into_body(), 1024 * 1024).collect(),
        )
        .await
        else {
            return failure(413, "Body");
        };
        let data = data.to_bytes();
        if data.is_empty() {
            json!({})
        } else if let Ok(b) = serde_json::from_slice(&data) {
            b
        } else {
            return failure(400, "JSON");
        }
    } else {
        json!({})
    };
    // Finish lifecycle transitions even if the browser closes mid-request.
    let result = if matches!(
        path.as_str(),
        "start" | "stop" | "vlan/host" | "vlan/join" | "vlan/stop"
    ) {
        tokio::spawn(async move { e.api(&path, post, b).await })
            .await
            .unwrap_or_else(|_| Err("Task failed".into()))
    } else {
        e.api(&path, post, b).await
    };
    match result {
        Ok(v) => respond(200, v.to_string(), false),
        Err(err) => failure(400, &err),
    }
}

pub async fn serve(listener: TcpListener, e: Arc<Engine>, key: String) -> io::Result<()> {
    let key = Arc::new(key);
    let slots = Arc::new(tokio::sync::Semaphore::new(32));
    loop {
        let (socket, _) = listener.accept().await?;
        let Ok(permit) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let e = e.clone();
        let key = key.clone();
        tokio::spawn(async move {
            let _permit = permit;
            let service = service_fn(move |req| {
                let e = e.clone();
                let key = key.clone();
                async move { Ok::<_, Infallible>(handle(req, e, key).await) }
            });
            let _ = http1::Builder::new()
                .keep_alive(false)
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(Duration::from_secs(5))
                .serve_connection(TokioIo::new(socket), service)
                .await;
        });
    }
}
pub async fn status(port: u16) -> io::Result<()> {
    timeout(Duration::from_secs(3),async{
        let mut stream=TcpStream::connect(("127.0.0.1",port)).await?;
        stream.write_all(format!("GET /api/status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes()).await?;
        let mut buf=String::new();
        stream.take(16384).read_to_string(&mut buf).await?;
        let (_,body)=buf.split_once("\r\n\r\n").ok_or(io::Error::other("Invalid response"))?;
        let v:serde_json::Value=serde_json::from_str(body)?;
        if !v["running"].is_boolean(){return Err(io::Error::other("Invalid status"))}
        println!("{v}");
        Ok(())
    }).await?
}

#[test]
fn complete_translations() {
    let html = include_str!("web_ui.html");
    let rows = html
        .split("const dictionary=`")
        .nth(1)
        .unwrap()
        .split('`')
        .next()
        .unwrap();
    let mut codes = vec![];
    for row in rows.lines() {
        let parts: Vec<_> = row.split('|').collect();
        assert_eq!(parts.len(), 47);
        assert!(parts.iter().all(|v| !v.trim().is_empty()));
        codes.push(parts[0]);
    }
    assert_eq!(
        codes,
        ["tr", "en", "ar", "ru", "de", "sl", "es", "zh", "pt", "pt-BR", "fr", "hi"]
    );
}

#[test]
fn mutations_are_post_only() {
    for path in [
        "start",
        "stop",
        "vlan/host",
        "toggle-eduroam",
        "import-config",
        "diag-mark",
    ] {
        assert!(!read_only(path))
    }
}
