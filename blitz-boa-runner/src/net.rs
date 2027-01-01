//! Network bridge for the Boa web backend.
//!
//! `blitz-vibey-script` exposes `__blitz_send_message` (JS -> embedder) and
//! `ScriptDocument::eval` (embedder -> JS). This module uses that pair as a
//! transport for standard `WebSocket` and `fetch` globals implemented in
//! `globals.js`, so web apps can talk to a real backend (e.g.
//! `openidea-server --web`) without patching the upstream Boa runtime.
//!
//! Protocol (JSON strings carried by `__blitz_send_message`):
//!   JS -> Rust: {"__blitz_net":"ws_connect","id":N,"url":"ws://..."}
//!               {"__blitz_net":"ws_send","id":N,"data":"..."}
//!               {"__blitz_net":"ws_close","id":N}
//!   Rust -> JS: __blitz_net_dispatch({"id":N,"type":"open"|"message"|"error"|"close",...})

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

use blitz_vibey_script::{DefaultScriptFetcher, FetchError, ScriptDocument, ScriptFetcher};
use serde_json::{json, Value};
use tungstenite::client::connect as ws_connect;
use tungstenite::error::Error as WsError;
use tungstenite::protocol::Message;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::WebSocket;
use url::Url;

type WsSocket = WebSocket<MaybeTlsStream<TcpStream>>;

struct WsConnection {
    id: u64,
    socket: WsSocket,
}

/// Manages local asset fetching and live WebSocket connections for one document.
pub struct NetBridge {
    dist_root: PathBuf,
    origin: Option<Url>,
    sockets: Vec<WsConnection>,
    extra_messages: Vec<String>,
}

impl NetBridge {
    pub fn new(dist_root: PathBuf, origin: Option<Url>) -> Self {
        Self {
            dist_root,
            origin,
            sockets: Vec::new(),
            extra_messages: Vec::new(),
        }
    }

    pub fn has_open_sockets(&self) -> bool {
        !self.sockets.is_empty()
    }

    pub fn take_extra_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.extra_messages)
    }

    /// Drain JS -> embedder messages, dispatch outbound socket frames, then
    /// read any inbound frames and deliver them back into the JS context.
    pub fn pump(&mut self, doc: &mut ScriptDocument, messages: Vec<String>) {
        for message in messages {
            if let Ok(value) = serde_json::from_str::<Value>(&message) {
                if value.get("__blitz_net").is_some() {
                    self.handle_net(doc, &value);
                    continue;
                }
            }
            self.extra_messages.push(message);
        }
        self.read_inbound(doc);
    }

    fn dispatch(doc: &mut ScriptDocument, id: u64, event: Value) {
        let mut obj = serde_json::Map::new();
        obj.insert("id".into(), json!(id));
        if let Some(map) = event.as_object() {
            for (k, v) in map {
                obj.insert(k.clone(), v.clone());
            }
        }
        let code = format!("__blitz_net_dispatch({});", Value::Object(obj));
        doc.eval(&code);
    }

    fn handle_net(&mut self, doc: &mut ScriptDocument, msg: &Value) {
        let Some(op) = msg.get("__blitz_net").and_then(Value::as_str) else {
            return;
        };
        let id = msg.get("id").and_then(Value::as_u64).unwrap_or(0);
        match op {
            "ws_connect" => {
                let Some(url) = msg.get("url").and_then(Value::as_str) else {
                    return;
                };
                match ws_connect(url) {
                    Ok((mut socket, _)) => {
                        if let MaybeTlsStream::Plain(stream) = socket.get_mut() {
                            let _ = stream.set_nonblocking(true);
                        }
                        self.sockets.push(WsConnection { id, socket });
                        Self::dispatch(doc, id, json!({"type": "open"}));
                    }
                    Err(error) => {
                        Self::dispatch(doc, id, json!({"type": "error", "message": error.to_string()}));
                        Self::dispatch(doc, id, json!({"type": "close", "code": 1006, "reason": error.to_string(), "wasClean": false}));
                    }
                }
            }
            "ws_send" => {
                let Some(data) = msg.get("data").and_then(Value::as_str) else {
                    return;
                };
                if let Some(conn) = self.sockets.iter_mut().find(|c| c.id == id) {
                    if let Err(error) = conn.socket.send(Message::Text(data.to_owned().into())) {
                        self.extra_messages.push(format!("ws_send({id}): {error}"));
                        if matches!(error, WsError::ConnectionClosed | WsError::AlreadyClosed | WsError::Io(_)) {
                            Self::dispatch(doc, id, json!({"type": "error", "message": error.to_string()}));
                            Self::dispatch(doc, id, json!({"type": "close", "code": 1006, "reason": error.to_string(), "wasClean": false}));
                            self.sockets.retain(|c| c.id != id);
                        }
                    }
                }
            }
            "ws_close" => {
                if let Some(conn) = self.sockets.iter_mut().find(|c| c.id == id) {
                    let _ = conn.socket.close(None);
                }
                Self::dispatch(doc, id, json!({"type": "close", "code": 1000, "reason": "", "wasClean": true}));
                self.sockets.retain(|c| c.id != id);
            }
            _ => {}
        }
    }

    fn read_inbound(&mut self, doc: &mut ScriptDocument) {
        let mut closed = Vec::new();
        for conn in &mut self.sockets {
            loop {
                match conn.socket.read() {
                    Ok(Message::Text(text)) => {
                        Self::dispatch(doc, conn.id, json!({"type": "message", "data": text.to_string()}));
                    }
                    Ok(Message::Binary(bytes)) => {
                        Self::dispatch(doc, conn.id, json!({"type": "message", "data": bytes.to_vec()}));
                    }
                    Ok(Message::Close(frame)) => {
                        let code = frame.as_ref().map(|f| f.code.into()).unwrap_or(1000);
                        let reason = frame
                            .as_ref()
                            .map(|f| f.reason.to_string())
                            .unwrap_or_default();
                        Self::dispatch(doc, conn.id, json!({"type": "close", "code": code, "reason": reason, "wasClean": true}));
                        closed.push(conn.id);
                        break;
                    }
                    Ok(Message::Ping(payload)) => {
                        let _ = conn.socket.send(Message::Pong(payload));
                    }
                    Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => {}
                    Err(WsError::Io(ref error)) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(error) => {
                        if matches!(error, WsError::ConnectionClosed | WsError::AlreadyClosed) {
                            Self::dispatch(doc, conn.id, json!({"type": "close", "code": 1000, "reason": "", "wasClean": true}));
                        } else {
                            Self::dispatch(doc, conn.id, json!({"type": "error", "message": error.to_string()}));
                            Self::dispatch(doc, conn.id, json!({"type": "close", "code": 1006, "reason": error.to_string(), "wasClean": false}));
                        }
                        closed.push(conn.id);
                        break;
                    }
                }
            }
        }
        if !closed.is_empty() {
            self.sockets.retain(|c| !closed.contains(&c.id));
        }
    }

    /// Fetch resources using local `dist/` files for the app origin, with a
    /// minimal synchronous HTTP GET fallback for backend endpoints.
    pub fn fetcher(&self) -> DistFetcher {
        DistFetcher {
            root: self.dist_root.clone(),
            origin: self.origin.clone(),
        }
    }
}

pub struct DistFetcher {
    root: PathBuf,
    origin: Option<Url>,
}

impl ScriptFetcher for DistFetcher {
    fn fetch(&self, url: &Url) -> Result<String, FetchError> {
        match url.scheme() {
            "data" => DefaultScriptFetcher.fetch(url),
            "file" => {
                let path = url
                    .to_file_path()
                    .map_err(|_| FetchError::InvalidData(format!("invalid file URL: {url}")))?;
                fs::read_to_string(path).map_err(FetchError::Io)
            }
            "http" | "https" => {
                if self.origin.as_ref().is_some_and(|origin| origin.origin() == url.origin()) {
                    let rel = url.path().trim_start_matches('/');
                    let path = self.root.join(rel);
                    if path.exists() {
                        return fs::read_to_string(path).map_err(FetchError::Io);
                    }
                    // Backend endpoints (e.g. /api/...) are handled over HTTP.
                }
                http_get(url)
            }
            scheme => Err(FetchError::UnsupportedScheme(scheme.to_string())),
        }
    }
}

/// Minimal synchronous HTTP/1.1 GET for backend status/asset endpoints.
fn http_get(url: &Url) -> Result<String, FetchError> {
    let host = url.host_str().ok_or_else(|| FetchError::InvalidData("missing host".into()))?;
    let port = url.port_or_known_default().ok_or_else(|| FetchError::InvalidData("missing port".into()))?;
    let addrs = (host, port)
        .to_socket_addrs()
        .map_err(FetchError::Io)?;
    let addr = addrs
        .into_iter()
        .next()
        .ok_or_else(|| FetchError::InvalidData(format!("cannot resolve {host}")))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(FetchError::Io)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let path = format!("{}{}", url.path(), match url.query() { Some(q) => format!("?{q}"), None => String::new() });
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).map_err(FetchError::Io)?;
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).map_err(FetchError::Io)?;
    let text = String::from_utf8_lossy(&raw);
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(404);
    let body = text.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    if (200..400).contains(&status) {
        Ok(body)
    } else {
        Err(FetchError::InvalidData(format!("HTTP {status} for {url}")))
    }
}
