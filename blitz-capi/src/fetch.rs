//! Async HTTP bridge for native form submission.
//!
//! Requests are executed on a background thread with `reqwest` (or delegated to
//! an injected host `NetworkRequestFn`). `fetch()` itself is handled by the
//! scriptc host's native implementation, so no response callback or completion
//! queue crosses into scriptc.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::c_fn;
use crate::state::{Callback, Handle, with_state};

/// `(doc, id, method, method_len, url, url_len, headers_json, headers_json_len, body, body_len, ctx)`.
pub type NetworkRequestFn = extern "C" fn(
    Handle,
    Handle,
    *const u8,
    usize,
    *const u8,
    usize,
    *const u8,
    usize,
    *const u8,
    usize,
    *mut c_void,
);

fn next_fetch_id() -> Handle {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1)
}

fn parse_headers(json: &str) -> HashMap<String, String> {
    let mut headers = HashMap::new();
    if let Ok(serde_json::Value::Array(entries)) = serde_json::from_str::<serde_json::Value>(json) {
        for entry in entries {
            if let Some(pair) = entry.as_array() {
                if pair.len() >= 2 {
                    if let (Some(name), Some(value)) = (pair[0].as_str(), pair[1].as_str()) {
                        headers.insert(name.to_string(), value.to_string());
                    }
                }
            }
        }
    }
    headers
}

pub(crate) fn resolve_url(doc: Handle, url: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_string();
    }
    let base = with_state(|s| {
        s.engines
            .values()
            .flat_map(|e| e.docs.iter())
            .find(|entry| *entry.0 == doc)
            .and_then(|(_, ds)| ds.url.clone())
            .unwrap_or_else(|| "http://localhost/".to_string())
    });
    if let Ok(base_url) = reqwest::Url::parse(&base) {
        if let Ok(joined) = base_url.join(url) {
            return joined.to_string();
        }
    }
    if url.starts_with('/') {
        format!("http://localhost{}", url)
    } else {
        format!("http://localhost/{}", url)
    }
}

fn spawn_builtin_fetch(method: String, url: String, headers: String, body: Vec<u8>) {
    std::thread::spawn(move || {
        let Ok(client) = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
        else {
            return;
        };
        let verb = match method.to_ascii_uppercase().as_str() {
            "GET" => reqwest::Method::GET,
            "POST" => reqwest::Method::POST,
            "PUT" => reqwest::Method::PUT,
            "DELETE" => reqwest::Method::DELETE,
            "PATCH" => reqwest::Method::PATCH,
            "HEAD" => reqwest::Method::HEAD,
            "OPTIONS" => reqwest::Method::OPTIONS,
            _ => reqwest::Method::GET,
        };
        let mut request = client.request(verb, &url);
        for (name, value) in parse_headers(&headers) {
            request = request.header(name, value);
        }
        if !body.is_empty() {
            request = request.body(body);
        }
        let _ = request.send();
    });
}

c_fn! {
    /// Register the retained async network-request callback for `engine`.
    blitz_set_network_callback(
        engine: Handle,
        func: Option<NetworkRequestFn>,
        ctx: *mut c_void,
        enabled: u32,
    ) -> () {
        with_state(|s| {
            if let Some(e) = s.engines.get_mut(&engine) {
                e.network_callback = if enabled == 0 { None } else { func.map(|func| Callback { func, ctx }) };
            }
        });
    }
}

/// Start an async HTTP request for native form submission; returns a request ID.
pub(crate) fn start_fetch(
    doc: Handle,
    method: String,
    url: String,
    headers_json: String,
    body: Vec<u8>,
) -> Handle {
    let network_cb = with_state(|s| {
        s.engines.values().find(|e| e.docs.contains_key(&doc)).and_then(|e| e.network_callback)
    });
    if !with_state(|s| s.engines.values().any(|e| e.docs.contains_key(&doc))) {
        return 0;
    }
    let id = next_fetch_id();
    let url = resolve_url(doc, &url);
    if let Some(cb) = network_cb {
        let m = method.as_bytes();
        let u = url.as_bytes();
        let h = headers_json.as_bytes();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (cb.func)(doc, id, m.as_ptr(), m.len(), u.as_ptr(), u.len(), h.as_ptr(), h.len(), body.as_ptr(), body.len(), cb.ctx);
        }));
    } else {
        spawn_builtin_fetch(method, url, headers_json, body);
    }
    id
}
