//! Thread-local engine state behind the C ABI.
//!
//! `blitz-dom`'s `BaseDocument` is not `Send` (it holds trait objects such as
//! `HtmlParserProvider`), so the C ABI is intentionally single-threaded: all
//! calls must happen on the thread that created the engine, which is also the
//! thread scriptc runs `main` and dispatches retained callbacks on.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::PathBuf;
use std::time::Instant;

use blitz_dom::{BaseDocument, NodeId};

use crate::events::QueuedEvent;
use crate::fetch::NetworkRequestFn;

pub type Handle = u32;

/// Error codes returned by C ABI functions that report failures.
pub const ERR_NOT_FOUND: i32 = -1;
pub const ERR_BUFFER_TOO_SMALL: i32 = -2;
pub const ERR_INVALID_ARG: i32 = -3;
pub const ERR_RENDER_FAILED: i32 = -4;

pub type EventFn =
    extern "C" fn(Handle, Handle, Handle, *const u8, usize, f32, f32, u32, u32, *mut c_void);
/// `(doc, target, current_target, name, name_len, x, y, key, modifiers, phase,
///  button, delta_x, delta_y, ctx) -> flags`.
pub type ListenerFn = extern "C" fn(
    Handle,
    Handle,
    Handle,
    *const u8,
    usize,
    f32,
    f32,
    u32,
    u32,
    u32,
    u32,
    f32,
    f32,
    *mut c_void,
) -> u32;
pub type LogFn = extern "C" fn(*const u8, usize, *mut c_void);
pub type RedrawFn = extern "C" fn(Handle, *mut c_void);
/// `(request id, DOMHighResTimeStamp in ms, ctx)`.
pub type AnimationFrameFn = extern "C" fn(Handle, f64, *mut c_void);
/// `(url, url_len, request id, ctx)` — emitted when Blitz needs a resource.
pub type ResourceFn = extern "C" fn(*const u8, usize, Handle, *mut c_void);
/// `(doc, reason mask, ctx)` — emitted after `resolve_frame` for documents with watched layout.
pub type LayoutFn = extern "C" fn(Handle, u32, *mut c_void);

std::thread_local! {
    static CLOCK_ORIGIN: Instant = Instant::now();
    /// Document and node handles are allocated from thread-global monotonic
    /// counters so multiple engines/windows never produce colliding handles.
    static NEXT_DOC_HANDLE: Cell<Handle> = const { Cell::new(0) };
    static NEXT_NODE_HANDLE: Cell<Handle> = const { Cell::new(0) };
}

pub fn next_doc_handle() -> Handle {
    NEXT_DOC_HANDLE.with(|c| {
        let next = c.get().wrapping_add(1).max(1);
        c.set(next);
        next
    })
}

pub fn next_node_handle() -> Handle {
    NEXT_NODE_HANDLE.with(|c| {
        let next = c.get().wrapping_add(1).max(1);
        c.set(next);
        next
    })
}

/// Monotonic millisecond clock shared by `performance.now()` and rAF timestamps.
pub fn now_ms() -> f64 {
    CLOCK_ORIGIN.with(|origin| origin.elapsed().as_secs_f64() * 1000.0)
}

#[derive(Clone, Copy)]
pub struct Callback<F> {
    pub func: F,
    pub ctx: *mut c_void,
}

/// Bidirectional mapping between stable C handles and `blitz-dom` `NodeId`s.
#[derive(Default)]
pub struct NodeMap {
    to_id: HashMap<Handle, NodeId>,
    to_handle: HashMap<NodeId, Handle>,
}

impl NodeMap {
    pub fn insert(&mut self, id: NodeId) -> Handle {
        if let Some(&handle) = self.to_handle.get(&id) {
            return handle;
        }
        let handle = next_node_handle();
        self.to_handle.insert(id, handle);
        self.to_id.insert(handle, id);
        handle
    }

    pub fn node_id(&self, handle: Handle) -> Option<NodeId> {
        self.to_id.get(&handle).copied()
    }

    pub fn node_id_to_handle(&self, id: NodeId) -> Option<Handle> {
        self.to_handle.get(&id).copied()
    }
}

pub struct DocumentState {
    pub engine: Handle,
    pub doc: BaseDocument,
    pub nodes: NodeMap,
    pub url: Option<String>,
    /// `(node handle, event name, capture)` → registered scriptc listener.
    /// One retained callback per phase; scriptc dispatches its own listener list.
    pub listeners: HashMap<(Handle, String, bool), Callback<ListenerFn>>,
    /// Layout notification reason mask requested by scriptc observers (0 = disabled).
    pub layout_watch_mask: u32,
}

impl DocumentState {
    pub fn new(engine: Handle, doc: BaseDocument, url: Option<String>) -> Self {
        let mut nodes = NodeMap::default();
        let root = doc.root_node().id;
        nodes.insert(root);
        Self {
            engine,
            doc,
            nodes,
            url,
            listeners: HashMap::new(),
            layout_watch_mask: 0,
        }
    }

    pub fn handle(&mut self, id: NodeId) -> Handle {
        self.nodes.insert(id)
    }

    pub fn id(&self, handle: Handle) -> Option<NodeId> {
        self.nodes.node_id(handle)
    }
}

pub struct Engine {
    pub docs: HashMap<Handle, DocumentState>,
    pub event_callback: Option<Callback<EventFn>>,
    pub log_callback: Option<Callback<LogFn>>,
    pub redraw_callback: Option<Callback<RedrawFn>>,
    pub animation_frame_callback: Option<Callback<AnimationFrameFn>>,
    pub resource_callback: Option<Callback<ResourceFn>>,
    pub layout_callback: Option<Callback<LayoutFn>>,
    pub network_callback: Option<Callback<NetworkRequestFn>>,
    pub pending_layout_reason: u32,
    pub pending_redraw: bool,
    pub pending_events: Vec<QueuedEvent>,
    /// rAF requests queued for the next frame, in registration order.
    pub raf_pending: Vec<Handle>,
    /// IDs cancelled while their frame batch is being dispatched.
    pub raf_cancelled: HashSet<Handle>,
    pub raf_running: bool,
    pub next_raf_id: Handle,
}

impl Engine {
    fn new() -> Self {
        Self {
            docs: HashMap::new(),
            event_callback: None,
            log_callback: None,
            redraw_callback: None,
            animation_frame_callback: None,
            resource_callback: None,
            layout_callback: None,
            network_callback: None,
            pending_layout_reason: 0,
            pending_redraw: false,
            pending_events: Vec::new(),
            raf_pending: Vec::new(),
            raf_cancelled: HashSet::new(),
            raf_running: false,
            next_raf_id: 0,
        }
    }

    pub fn event_callback(&self) -> Option<Callback<EventFn>> {
        self.event_callback
    }

    pub fn request_animation_frame(&mut self) -> Handle {
        self.next_raf_id = self.next_raf_id.wrapping_add(1).max(1);
        let id = self.next_raf_id;
        self.raf_pending.push(id);
        id
    }

    pub fn cancel_animation_frame(&mut self, id: Handle) {
        if self.raf_running {
            self.raf_cancelled.insert(id);
        } else {
            self.raf_pending.retain(|&pending| pending != id);
            self.raf_cancelled.remove(&id);
        }
    }

    /// Take the current frame's request batch, marking a dispatch in progress.
    ///
    /// Requests registered by a callback land in `raf_pending` for the next frame.
    pub fn take_animation_frame_batch(&mut self) -> Vec<Handle> {
        if self.raf_running {
            return Vec::new();
        }
        let batch = std::mem::take(&mut self.raf_pending);
        if !batch.is_empty() {
            self.raf_running = true;
        }
        batch
    }
}

/// Report a diagnostic to every registered log callback.
pub fn emit_log(message: &str) {
    with_state(|s| {
        for engine in s.engines.values() {
            if let Some(cb) = engine.log_callback {
                (cb.func)(message.as_ptr(), message.len(), cb.ctx);
            }
        }
    });
}

/// Signal a redraw request to the document's engine callback.
pub fn emit_redraw(engine: Handle, doc: Handle) {
    let callback = with_state(|s| {
        let engine = s.engines.get_mut(&engine)?;
        if !engine.pending_redraw {
            return None;
        }
        engine.pending_redraw = false;
        engine.redraw_callback
    });
    if let Some(cb) = callback {
        (cb.func)(doc, cb.ctx);
    }
}

/// Record a layout change reason to be delivered on the next `resolve_frame`.
pub fn mark_layout_reason(engine: Handle, mask: u32) {
    with_state(|s| {
        if let Some(e) = s.engines.get_mut(&engine) {
            e.pending_layout_reason |= mask;
        }
    });
}

#[derive(Default)]
pub struct State {
    pub engines: HashMap<Handle, Engine>,
    pub next_engine: Handle,
    pub canvases: HashMap<Handle, crate::canvas::CanvasSurface>,
    pub gradients: HashMap<Handle, peniko::Gradient>,
    pub paths: HashMap<Handle, kurbo::BezPath>,
    pub patterns: HashMap<Handle, crate::canvas::CanvasPatternData>,
    pub next_canvas: Handle,
    pub next_gradient: Handle,
    pub next_path: Handle,
    pub next_pattern: Handle,
    pub next_resource: Handle,
    /// Blitz `NetHandler`s awaiting bytes from the scriptc host: `(doc, url, handler)`.
    pub pending_resources: HashMap<Handle, (Handle, String, Box<dyn blitz_traits::net::NetHandler>)>,
    /// Selected files for `<input type="file">` nodes, keyed by `(doc, node)`.
    pub selected_files: HashMap<(Handle, Handle), Vec<PathBuf>>,
    /// Dirty values of form controls whose Blitz text editor has not been
    /// initialized yet; kept separate from the default `value` attribute so
    /// `form.reset()` restores the original default.
    pub dirty_values: HashMap<(Handle, Handle), String>,
}

impl State {
    pub fn insert_engine(&mut self) -> Handle {
        self.next_engine = self.next_engine.wrapping_add(1).max(1);
        let handle = self.next_engine;
        self.engines.insert(handle, Engine::new());
        handle
    }
}

std::thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static DEFERRED_STATE_WORK: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(Vec::new()) };
    static DRAINING_DEFERRED: Cell<bool> = const { Cell::new(false) };
}

pub fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let result = STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.get_or_insert_with(State::default);
        f(state)
    });
    drain_deferred();
    result
}

/// Run `work` now when no `State` borrow is active, otherwise queue it until
/// the outermost `with_state` call has released its borrow.
///
/// `blitz-dom`'s mutator can synchronously call `NetProvider::fetch` while the
/// C API holds `&mut State` (for example `blitz_node_insert_before` inserting
/// an `<img>`). The scriptc resource callback re-enters the C ABI synchronously,
/// so both registration and callback dispatch must happen outside the borrow.
pub fn defer_if_state_borrowed(work: impl FnOnce() + 'static) {
    let reentrant = DRAINING_DEFERRED.with(|d| d.get())
        || STATE.with(|cell| cell.try_borrow_mut().is_err());
    if !reentrant {
        work();
        return;
    }
    DEFERRED_STATE_WORK.with(|q| q.borrow_mut().push(Box::new(work)));
}

fn drain_deferred() {
    if DRAINING_DEFERRED.with(|d| d.replace(true)) {
        return;
    }
    // Bound the queue so a pathological callback cannot spin forever.
    for _ in 0..4096 {
        let work = DEFERRED_STATE_WORK.with(|q| {
            let mut q = q.borrow_mut();
            if q.is_empty() { None } else { Some(q.remove(0)) }
        });
        let Some(work) = work else {
            DRAINING_DEFERRED.with(|d| d.set(false));
            return;
        };
        work();
    }
    DEFERRED_STATE_WORK.with(|q| q.borrow_mut().clear());
    DRAINING_DEFERRED.with(|d| d.set(false));
    eprintln!("blitz-capi: deferred state work queue overflow");
}

/// Write `bytes` into a caller-owned buffer, returning the byte count or
/// [`ERR_BUFFER_TOO_SMALL`].
pub fn write_bytes(bytes: &[u8], out: *mut u8, cap: usize) -> i32 {
    if out.is_null() || cap < bytes.len() {
        return ERR_BUFFER_TOO_SMALL;
    }
    // SAFETY: caller promises `out` points to at least `cap` writable bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    bytes.len() as i32
}

/// Borrow a caller-owned writable buffer with a known capacity.
///
/// # Safety
/// `ptr` must point to at least `len` writable bytes (or be null when `len == 0`).
pub unsafe fn out_slice<'a>(ptr: *mut u8, len: usize) -> &'a mut [u8] {
    if ptr.is_null() || len == 0 {
        &mut []
    } else {
        // SAFETY: upheld by the caller.
        unsafe { std::slice::from_raw_parts_mut(ptr, len) }
    }
}

/// Borrow a caller-owned UTF-8 input span.
///
/// # Safety
/// `ptr` must point to at least `len` readable bytes (or be null when `len == 0`).
pub unsafe fn in_str<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() {
        return if len == 0 { Some("") } else { None };
    }
    // SAFETY: upheld by the caller.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).ok()
}
