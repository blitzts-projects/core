//! Async HTTP fetch bridge for `fetch()` in scriptc.
//!
//! Requests are executed on a background thread with `reqwest` (or delegated to
//! an injected host `NetworkRequestFn`), and their responses are queued in a
//! thread-safe FIFO. The single-threaded engine pumps that queue during
//! `blitz_document_resolve` / `blitz_document_drain_fetches`, delivering
//! responses to the retained `FetchResponseFn` which resolves the JS Promise.
//!
//! No Rust object or allocation crosses into scriptc: every payload is a
//! `(const uint8_t *, size_t)` UTF-8/byte span valid for the callback call.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::c_fn;
use crate::state::{Callback, Handle, in_str, out_slice, with_state};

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
/// `(doc, id, status, headers_json, headers_json_len, body, body_len, ctx)`.
/// `status == 0` means a network error; `body` then holds the error message.
pub type FetchResponseFn =
    extern "C" fn(Handle, Handle, u32, *const u8, usize, *const u8, usize, *mut c_void);

#[derive(Clone, Debug)]
pub(crate) struct FetchCompletion {
    pub doc: Handle,
    pub id: Handle,
    pub status: u32,
    pub headers_json: String,
    pub body: Vec<u8>,
}

fn completions() -> &'static Mutex<VecDeque<FetchCompletion>> {
    static QUEUE: OnceLock<Mutex<VecDeque<FetchCompletion>>> = OnceLock::new();
    QUEUE.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn active_requests() -> &'static Mutex<HashSet<(Handle, Handle)>> {
    static ACTIVE: OnceLock<Mutex<HashSet<(Handle, Handle)>>> = OnceLock::new();
    ACTIVE.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Requests whose Promise has already been rejected by `AbortController.abort()`.
/// Any late completion from the background thread or host provider is dropped.
fn aborted_requests() -> &'static Mutex<HashSet<(Handle, Handle)>> {
    static ABORTED: OnceLock<Mutex<HashSet<(Handle, Handle)>>> = OnceLock::new();
    ABORTED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn next_fetch_id() -> Handle {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed).wrapping_add(1).max(1)
}

fn enqueue(completion: FetchCompletion) {
    if aborted_requests().lock().ok().is_some_and(|set| set.contains(&(completion.doc, completion.id))) {
        return;
    }
    if let Ok(mut queue) = completions().lock() {
        queue.push_back(completion);
    }
}

/// Deliver the synthetic error completion for an explicit abort; bypasses the
/// aborted-request filter so direct C ABI callers still receive the callback.
fn enqueue_abort(doc: Handle, id: Handle) {
    if let Ok(mut queue) = completions().lock() {
        queue.push_back(FetchCompletion {
            doc,
            id,
            status: 0,
            headers_json: String::new(),
            body: b"Aborted".to_vec(),
        });
    }
}

/// Deliver all queued fetch completions belonging to `engine` (or `doc` when
/// non-zero). Returns the number delivered.
pub(crate) fn deliver_fetch_completions(engine: Handle, doc: Handle) -> u32 {
    let batch: Vec<FetchCompletion> = {
        let Ok(mut queue) = completions().lock() else { return 0 };
        let mut kept = VecDeque::new();
        let mut batch = Vec::new();
        while let Some(item) = queue.pop_front() {
            let owner = with_state(|s| {
                s.engines
                    .values()
                    .find(|e| e.docs.contains_key(&item.doc))
                    .map(|e| (e.docs.get(&item.doc).map(|ds| ds.engine), e.fetch_response_callback))
            });
            let matches = match owner {
                Some((Some(owner_engine), _)) if owner_engine == engine && (doc == 0 || item.doc == doc) => true,
                _ => false,
            };
            if matches {
                batch.push(item);
            } else {
                kept.push_back(item);
            }
        }
        *queue = kept;
        batch
    };
    if batch.is_empty() {
        return 0;
    }
    let callback = with_state(|s| {
        let e = s.engines.get(&engine)?;
        if doc != 0 && !e.docs.contains_key(&doc) {
            return None;
        }
        e.fetch_response_callback
    });
    let Some(cb) = callback else { return 0 };
    let mut delivered = 0;
    for item in batch {
        let headers = item.headers_json.as_bytes();
        let body = item.body.as_slice();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (cb.func)(item.doc, item.id, item.status, headers.as_ptr(), headers.len(), body.as_ptr(), body.len(), cb.ctx);
        }));
        delivered += 1;
    }
    delivered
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

fn headers_to_json(headers: &reqwest::header::HeaderMap) -> String {
    let mut entries: Vec<[&str; 2]> = Vec::new();
    for (name, value) in headers.iter() {
        if let Ok(text) = value.to_str() {
            entries.push([name.as_str(), text]);
        }
    }
    serde_json::to_string(&entries).unwrap_or_else(|_| "[]".to_string())
}

fn spawn_builtin_fetch(doc: Handle, id: Handle, method: String, url: String, headers: String, body: Vec<u8>) {
    std::thread::spawn(move || {
        let client = match reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(30)).build() {
            Ok(client) => client,
            Err(err) => {
                enqueue(FetchCompletion { doc, id, status: 0, headers_json: String::new(), body: err.to_string().into_bytes() });
                return;
            }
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
        let completion = match request.send() {
            Ok(response) => {
                let status = response.status().as_u16() as u32;
                let headers_json = headers_to_json(response.headers());
                match response.bytes() {
                    Ok(bytes) => FetchCompletion { doc, id, status, headers_json, body: bytes.to_vec() },
                    Err(err) => FetchCompletion { doc, id, status: 0, headers_json: String::new(), body: err.to_string().into_bytes() },
                }
            }
            Err(err) => FetchCompletion { doc, id, status: 0, headers_json: String::new(), body: err.to_string().into_bytes() },
        };
        active_requests().lock().ok().map(|mut set| set.remove(&(doc, id)));
        aborted_requests().lock().ok().map(|mut set| set.remove(&(doc, id)));
        enqueue(completion);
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

c_fn! {
    /// Register the retained fetch-response delivery callback for `engine`.
    blitz_set_fetch_response_callback(
        engine: Handle,
        func: Option<FetchResponseFn>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.fetch_response_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

/// Start an async HTTP request (used by both `fetch()` and form submission).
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
    active_requests().lock().ok().map(|mut set| set.insert((doc, id)));
    aborted_requests().lock().ok().map(|mut set| set.remove(&(doc, id)));
    let url = resolve_url(doc, &url);
    if let Some(cb) = network_cb {
        let m = method.as_bytes();
        let u = url.as_bytes();
        let h = headers_json.as_bytes();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (cb.func)(doc, id, m.as_ptr(), m.len(), u.as_ptr(), u.len(), h.as_ptr(), h.len(), body.as_ptr(), body.len(), cb.ctx);
        }));
    } else {
        spawn_builtin_fetch(doc, id, method, url, headers_json, body);
    }
    id
}

c_fn! {
    /// Start an async HTTP fetch; returns a request ID whose response is pumped via the fetch callback.
    blitz_document_fetch_start(
        doc: Handle,
        method_ptr: *const u8,
        method_len: usize,
        url_ptr: *const u8,
        url_len: usize,
        headers_ptr: *const u8,
        headers_len: usize,
        body_ptr: *mut u8,
        body_len: usize,
    ) -> Handle {
        let (Some(method), Some(url), Some(headers_json)) = (
            unsafe { in_str(method_ptr, method_len) },
            unsafe { in_str(url_ptr, url_len) },
            unsafe { in_str(headers_ptr, headers_len) },
        ) else {
            return 0;
        };
        let body = unsafe { out_slice(body_ptr, body_len) }.to_vec();
        start_fetch(doc, method.to_string(), url.to_string(), headers_json.to_string(), body)
    }
}

c_fn! {
    /// Abort an in-flight fetch request and suppress late completions.
    blitz_document_fetch_abort(doc: Handle, id: Handle) -> () {
        aborted_requests().lock().ok().map(|mut set| set.insert((doc, id)));
        let removed = active_requests().lock().ok().is_some_and(|mut set| set.remove(&(doc, id)));
        if removed {
            enqueue_abort(doc, id);
        }
    }
}

c_fn! {
    /// Deliver an HTTP fetch response from any thread (status 0 means network error).
    blitz_document_fetch_complete(
        doc: Handle,
        id: Handle,
        status: u32,
        headers_ptr: *const u8,
        headers_len: usize,
        body_ptr: *mut u8,
        body_len: usize,
    ) -> () {
        let Some(headers) = (unsafe { in_str(headers_ptr, headers_len) }) else { return };
        let body = unsafe { out_slice(body_ptr, body_len) }.to_vec();
        active_requests().lock().ok().map(|mut set| set.remove(&(doc, id)));
        enqueue(FetchCompletion {
            doc,
            id,
            status,
            headers_json: headers.to_string(),
            body,
        });
    }
}

c_fn! {
    /// Deliver a fetch network error from any thread.
    blitz_document_fetch_fail(doc: Handle, id: Handle, error_ptr: *const u8, error_len: usize) -> () {
        let Some(error) = (unsafe { in_str(error_ptr, error_len) }) else { return };
        active_requests().lock().ok().map(|mut set| set.remove(&(doc, id)));
        enqueue(FetchCompletion {
            doc,
            id,
            status: 0,
            headers_json: String::new(),
            body: error.to_string().into_bytes(),
        });
    }
}

c_fn! {
    /// Drain completed fetch responses for `doc`, returning the number delivered.
    blitz_document_drain_fetches(doc: Handle) -> u32 {
        let Some(engine) = with_state(|s| s.engines.values().find(|e| e.docs.contains_key(&doc)).map(|e| e.docs.get(&doc).and_then(|ds| Some(ds.engine)).unwrap_or(0))) else {
            return 0;
        };
        deliver_fetch_completions(engine, doc)
    }
}
