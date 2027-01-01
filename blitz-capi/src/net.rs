//! Resource loading bridge: implements Blitz's `NetProvider` by forwarding
//! requests to a retained scriptc callback, which supplies the bytes (or an
//! error) through the C ABI. No network stack is embedded in the C library.

use std::ffi::c_void;
use std::sync::Arc;

use blitz_traits::net::{Bytes, NetHandler, NetProvider, Request};

use crate::c_fn;
use crate::document::find_doc;
use crate::state::{Callback, Handle, ResourceFn, defer_if_state_borrowed, emit_redraw, in_str, out_slice, with_state};

/// Safe because `blitz-capi` is thread-local: the callback is installed and
/// invoked on the engine's owning thread only (see `state.rs`).
struct SendCallback(Callback<ResourceFn>);
unsafe impl Send for SendCallback {}
unsafe impl Sync for SendCallback {}

pub(crate) struct CallbackNetProvider {
    callback: SendCallback,
    doc: Handle,
}

impl NetProvider for CallbackNetProvider {
    fn fetch(&self, _doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url.to_string();
        let cb = self.callback.0;
        let doc = self.doc;
        defer_if_state_borrowed(move || {
            let id = with_state(|s| {
                s.next_resource = s.next_resource.wrapping_add(1).max(1);
                let id = s.next_resource;
                s.pending_resources.insert(id, (doc, url.clone(), handler));
                id
            });
            let bytes = url.as_bytes();
            (cb.func)(bytes.as_ptr(), bytes.len(), id, cb.ctx);
        });
    }
}

/// Build a `NetProvider` from a retained scriptc resource callback.
pub(crate) fn provider_from_callback(cb: Callback<ResourceFn>, doc: Handle) -> Arc<dyn NetProvider> {
    Arc::new(CallbackNetProvider {
        callback: SendCallback(cb),
        doc,
    })
}

c_fn! {
    /// Register the retained resource-request callback for `engine`.
    blitz_set_resource_callback(
        engine: Handle,
        func: Option<ResourceFn>,
        ctx: *mut c_void,
    ) -> () {
        let Some(func) = func else { return };
        let cb = Callback { func, ctx };
        with_state(|s| {
            if let Some(e) = s.engines.get_mut(&engine) {
                e.resource_callback = Some(cb);
                for (&doc_handle, ds) in e.docs.iter_mut() {
                    ds.doc.set_net_provider(provider_from_callback(cb, doc_handle));
                }
            }
        });
    }
}

c_fn! {
    /// Deliver bytes for a pending resource request.
    blitz_document_provide_resource(
        _doc: Handle,
        request_id: Handle,
        data_ptr: *mut u8,
        data_len: usize,
    ) -> () {
        let pending = with_state(|s| s.pending_resources.remove(&request_id));
        let Some((doc, url, handler)) = pending else { return };
        // SAFETY: caller promises `data_ptr` points to at least `data_len` readable bytes.
        let bytes = unsafe { out_slice(data_ptr, data_len) };
        handler.bytes(url, Bytes::copy_from_slice(bytes));
        let engine = with_state(|s| {
            let engine = find_doc(s, doc).map(|ds| ds.engine)?;
            if let Some(e) = s.engines.get_mut(&engine) {
                e.pending_redraw = true;
            }
            Some(engine)
        });
        if let Some(engine) = engine {
            emit_redraw(engine, doc);
        }
    }
}

c_fn! {
    /// Report a failed resource request.
    blitz_document_fail_resource(
        _doc: Handle,
        request_id: Handle,
        error_ptr: *const u8,
        error_len: usize,
    ) -> () {
        let error = unsafe { in_str(error_ptr, error_len) }.unwrap_or("resource failed");
        let pending = with_state(|s| s.pending_resources.remove(&request_id));
        let Some((_doc, url, handler)) = pending else { return };
        handler.error(url, error.to_string());
    }
}

c_fn! {
    /// Request a URL through the engine's resource provider; returns a request
    /// ID whose bytes are delivered via `blitz_document_provide_resource`.
    blitz_document_fetch_resource(doc: Handle, url_ptr: *const u8, url_len: usize) -> Handle {
        let Some(url) = (unsafe { in_str(url_ptr, url_len) }) else {
            return 0;
        };
        let target = with_state(|s| find_doc(s, doc).map(|ds| ds.engine));
        let Some(engine) = target else { return 0 };
        let cb = with_state(|s| s.engines.get(&engine).and_then(|e| e.resource_callback));
        let Some(cb) = cb else { return 0 };
        let id = with_state(|s| {
            s.next_resource = s.next_resource.wrapping_add(1).max(1);
            let id = s.next_resource;
            s.pending_resources.insert(id, (doc, url.to_string(), Box::new(NoopHandler)));
            id
        });
        let bytes = url.as_bytes();
        (cb.func)(bytes.as_ptr(), bytes.len(), id, cb.ctx);
        id
    }
}

/// Handler for explicit scriptc-initiated fetches (not tied to a DOM node).
struct NoopHandler;
impl NetHandler for NoopHandler {
    fn bytes(self: Box<Self>, _resolved_url: String, _bytes: Bytes) {}
}
