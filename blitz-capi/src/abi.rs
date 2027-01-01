//! Single source of truth for the Blitz C ABI.
//!
//! [`BINDINGS`] describes every exported C function once. From it we generate:
//!
//! - `include/blitz.h` — the C header for native embedders;
//! - `examples/scriptc-app/blitz.d.ts` — TypeScript declarations for `scriptc`;
//! - `examples/scriptc-app/ffi.json` — the `--ffi` manifest for `scriptc build`.
//!
//! Keeping one table avoids drift between the Rust definitions, the C header,
//! and the scriptc manifest.

use serde::Serialize;

pub const ABI_VERSION: u32 = 2;
pub const FFI_FORMAT: u32 = 6;
/// Path from `examples/scriptc-app/ffi.json` to the workspace release staticlib.
pub const STATIC_LIB_RELATIVE: &str = "../../../target/release/libblitz_capi.a";

/// Callback descriptor ids used in [`Param::Callback`] / [`Param::Context`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackId {
    Event,
    Listener,
    Log,
    Redraw,
    AnimationFrame,
    Resource,
    Layout,
    NetworkRequest,
    FetchResponse,
}

impl CallbackId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Event => "event",
            Self::Listener => "listener",
            Self::Log => "log",
            Self::Redraw => "redraw",
            Self::AnimationFrame => "animation_frame",
            Self::Resource => "resource",
            Self::Layout => "layout",
            Self::NetworkRequest => "network_request",
            Self::FetchResponse => "fetch_response",
        }
    }

    pub const fn c_type(self) -> &'static str {
        match self {
            Self::Event => "blitz_event_callback",
            Self::Listener => "blitz_listener_callback",
            Self::Log => "blitz_log_callback",
            Self::Redraw => "blitz_redraw_callback",
            Self::AnimationFrame => "blitz_animation_frame_callback",
            Self::Resource => "blitz_resource_callback",
            Self::Layout => "blitz_layout_callback",
            Self::NetworkRequest => "blitz_network_request_callback",
            Self::FetchResponse => "blitz_fetch_response_callback",
        }
    }

    /// Parameters of the callback itself, excluding the trailing `void *ctx`.
    pub const fn params(self) -> &'static [AbiType] {
        match self {
            Self::Event => &[
                AbiType::U32,
                AbiType::U32,
                AbiType::U32,
                AbiType::String,
                AbiType::F32,
                AbiType::F32,
                AbiType::U32,
                AbiType::U32,
            ],
            Self::Listener => &[
                AbiType::U32,
                AbiType::U32,
                AbiType::U32,
                AbiType::String,
                AbiType::F32,
                AbiType::F32,
                AbiType::U32,
                AbiType::U32,
                AbiType::U32,
                AbiType::U32,
                AbiType::F32,
                AbiType::F32,
            ],
            Self::Log => &[AbiType::String],
            Self::Redraw => &[AbiType::U32],
            Self::AnimationFrame => &[AbiType::U32, AbiType::F64],
            Self::Resource => &[AbiType::String, AbiType::U32],
            Self::Layout => &[AbiType::U32, AbiType::U32],
            Self::NetworkRequest => &[
                AbiType::U32,
                AbiType::U32,
                AbiType::String,
                AbiType::String,
                AbiType::String,
                AbiType::Bytes,
            ],
            Self::FetchResponse => &[
                AbiType::U32,
                AbiType::U32,
                AbiType::U32,
                AbiType::String,
                AbiType::Bytes,
            ],
        }
    }

    /// Return type of the callback itself. Listener callbacks return a bitmask
    /// of `EVENT_FLAG_*` bits (stop propagation / prevent default).
    pub const fn returns(self) -> AbiType {
        match self {
            Self::Listener => AbiType::U32,
            _ => AbiType::Void,
        }
    }
}

/// Flags a scriptc DOM listener callback may return to the C event dispatcher.
pub const EVENT_FLAG_STOP_PROPAGATION: u32 = 1;
pub const EVENT_FLAG_STOP_IMMEDIATE: u32 = 2;
pub const EVENT_FLAG_PREVENT_DEFAULT: u32 = 4;

/// Reasons a layout notification is pushed to scriptc (`LayoutFn` mask).
pub const LAYOUT_REASON_RESIZE: u32 = 1;
pub const LAYOUT_REASON_VIEWPORT: u32 = 2;
pub const LAYOUT_REASON_SCROLL: u32 = 4;
/// Requested by observers that depend on position changes without a resize event.
pub const LAYOUT_REASON_FRAME: u32 = 8;

/// ABI classes supported by scriptc's Native FFI (format 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbiType {
    Void,
    Bool,
    U32,
    I32,
    F32,
    F64,
    /// `const uint8_t *ptr, size_t len` — UTF-8 input string.
    String,
    /// `uint8_t *out, size_t cap` — caller-owned writable buffer.
    MutBytes,
    /// `const uint8_t *ptr, size_t len` — raw byte span (read-only).
    Bytes,
}

impl AbiType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Void => "void",
            Self::Bool => "bool",
            Self::U32 => "u32",
            Self::I32 => "i32",
            Self::F32 => "f32",
            Self::F64 => "f64",
            Self::String => "string",
            Self::MutBytes => "mutable-bytes",
            Self::Bytes => "bytes",
        }
    }

    pub const fn c_type(self) -> &'static str {
        match self {
            Self::Void => "void",
            Self::Bool => "bool",
            Self::U32 => "uint32_t",
            Self::I32 => "int32_t",
            Self::F32 => "float",
            Self::F64 => "double",
            Self::String | Self::Bytes => "const uint8_t *",
            Self::MutBytes => "uint8_t *",
        }
    }

    pub const fn ts_type(self) -> &'static str {
        match self {
            Self::Void => "void",
            Self::Bool => "boolean",
            Self::U32 | Self::I32 | Self::F32 | Self::F64 => "number",
            Self::String => "string",
            Self::MutBytes | Self::Bytes => "Uint8Array",
        }
    }

    /// C parameter fragment(s) for an argument named `name`.
    ///
    /// `string`, `bytes` and `mutable-bytes` each expand to a pointer/length
    /// pair on the C side while remaining a single argument in TypeScript and
    /// in the scriptc manifest.
    pub fn c_params(self, name: &str) -> String {
        match self {
            Self::String | Self::Bytes => format!("const uint8_t *{name}_ptr, size_t {name}_len"),
            Self::MutBytes => format!("uint8_t *{name}_ptr, size_t {name}_len"),
            _ => format!("{} {name}", self.c_type()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    Value(AbiType),
    Callback(CallbackId),
    Context(CallbackId),
}

#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub ts_name: &'static str,
    pub symbol: &'static str,
    pub params: &'static [Param],
    pub returns: AbiType,
    pub doc: &'static str,
}

macro_rules! bindings {
    ($($doc:literal; $ts:ident / $sym:ident ($($param:expr),* $(,)?) -> $ret:ident;)*) => {
        pub static BINDINGS: &[Binding] = &[
            $(Binding {
                ts_name: stringify!($ts),
                symbol: stringify!($sym),
                params: &[$($param),*],
                returns: AbiType::$ret,
                doc: $doc,
            },)*
        ];
    };
}

use AbiType as T;
use Param::{Callback as Cb, Context as Ctx, Value as V};

bindings! {
    "Return the C ABI version (2)."; blitzAbiVersion / blitz_abi_version () -> U32;
    "Create an engine bound to the calling thread; returns an engine handle."; blitzEngineCreate / blitz_engine_create () -> U32;
    "Destroy an engine and all of its documents."; blitzEngineDestroy / blitz_engine_destroy (V(T::U32)) -> Void;
    "Register the retained engine-level DOM event callback."; blitzSetEventCallback / blitz_set_event_callback (V(T::U32), Cb(CallbackId::Event), Ctx(CallbackId::Event)) -> Void;
    "Register the retained log callback."; blitzSetLogCallback / blitz_set_log_callback (V(T::U32), Cb(CallbackId::Log), Ctx(CallbackId::Log)) -> Void;
    "Register the retained redraw-request callback."; blitzSetRedrawCallback / blitz_set_redraw_callback (V(T::U32), Cb(CallbackId::Redraw), Ctx(CallbackId::Redraw)) -> Void;
    "Register the retained animation-frame callback."; blitzSetAnimationFrameCallback / blitz_set_animation_frame_callback (V(T::U32), Cb(CallbackId::AnimationFrame), Ctx(CallbackId::AnimationFrame)) -> Void;
    "Register the retained resource-request callback for `engine`."; blitzSetResourceCallback / blitz_set_resource_callback (V(T::U32), Cb(CallbackId::Resource), Ctx(CallbackId::Resource)) -> Void;
    "Register the retained layout-changed callback for `engine`."; blitzSetLayoutCallback / blitz_set_layout_callback (V(T::U32), Cb(CallbackId::Layout), Ctx(CallbackId::Layout)) -> Void;
    "Set the layout notification reason mask for `doc` (0 disables)."; blitzDocumentWatchLayout / blitz_document_watch_layout (V(T::U32), V(T::U32)) -> Void;
    "Deliver bytes for a pending resource request."; blitzDocumentProvideResource / blitz_document_provide_resource (V(T::U32), V(T::U32), V(T::MutBytes)) -> Void;
    "Report a failed resource request."; blitzDocumentFailResource / blitz_document_fail_resource (V(T::U32), V(T::U32), V(T::String)) -> Void;
    "Request a URL through the engine's resource provider."; blitzDocumentFetchResource / blitz_document_fetch_resource (V(T::U32), V(T::String)) -> U32;
    "Return monotonic milliseconds since the clock origin."; blitzNow / blitz_now () -> F64;

    "Parse HTML into a document owned by `engine`."; blitzDocumentFromHtml / blitz_document_from_html (V(T::U32), V(T::String)) -> U32;
    "Parse XML/XHTML into a document owned by `engine`."; blitzDocumentFromXml / blitz_document_from_xml (V(T::U32), V(T::String)) -> U32;
    "Destroy a document."; blitzDocumentDestroy / blitz_document_destroy (V(T::U32)) -> Void;
    "Set the base URL used to resolve relative resource URLs."; blitzDocumentSetBaseUrl / blitz_document_set_base_url (V(T::U32), V(T::String)) -> Void;
    "Set the document viewport (width, height, device scale)."; blitzDocumentSetViewport / blitz_document_set_viewport (V(T::U32), V(T::F32), V(T::F32), V(T::F32)) -> Void;
    "Write viewport [width, height, scale] as 3 f32 into `out`; returns true on success."; blitzDocumentViewport / blitz_document_viewport (V(T::U32), V(T::MutBytes)) -> Bool;
    "Resolve style and layout for a frame at `now_ms`, dispatching queued events."; blitzDocumentResolve / blitz_document_resolve (V(T::U32), V(T::F64)) -> Void;
    "Flush pending events; returns true if any were dispatched."; blitzDocumentPoll / blitz_document_poll (V(T::U32)) -> Bool;
    "Render the resolved document into `out` as RGBA8; returns byte count or negative error."; blitzDocumentRender / blitz_document_render (V(T::U32), V(T::MutBytes)) -> I32;
    "Render `doc` and write a PNG file at `path`; returns RGBA byte count or negative error."; blitzDocumentSavePng / blitz_document_save_png (V(T::U32), V(T::String)) -> I32;
    "Write document title into `out`; returns byte count, -1 if missing, -2 if too small."; blitzDocumentTitle / blitz_document_title (V(T::U32), V(T::MutBytes)) -> I32;
    "Return the document root node handle."; blitzDocumentRoot / blitz_document_root (V(T::U32)) -> U32;
    "Find an element by `id`."; blitzDocumentGetElementById / blitz_document_get_element_by_id (V(T::U32), V(T::String)) -> U32;
    "Find the first element matching a CSS selector."; blitzDocumentQuerySelector / blitz_document_query_selector (V(T::U32), V(T::String)) -> U32;
    "Parse HTML with an extra UA stylesheet appended to the cascade."; blitzDocumentFromHtmlWithCss / blitz_document_from_html_with_css (V(T::U32), V(T::String), V(T::String)) -> U32;
    "Synthesize a click on `node`."; blitzDocumentSynthesizeClick / blitz_document_synthesize_click (V(T::U32), V(T::U32)) -> Void;
    "Dispatch a key-down UI event (key code, modifier bitmask)."; blitzDocumentDispatchKeyDown / blitz_document_dispatch_key_down (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Dispatch a key-up UI event (key code, modifier bitmask)."; blitzDocumentDispatchKeyUp / blitz_document_dispatch_key_up (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Dispatch a pointer UI event (kind: 1=down, 2=up, 3=move; x, y, button, modifiers)."; blitzDocumentDispatchPointer / blitz_document_dispatch_pointer (V(T::U32), V(T::U32), V(T::F32), V(T::F32), V(T::U32), V(T::U32)) -> Void;
    "Dispatch a wheel UI event (x, y, delta_x, delta_y, modifiers)."; blitzDocumentDispatchWheel / blitz_document_dispatch_wheel (V(T::U32), V(T::F32), V(T::F32), V(T::F32), V(T::F32), V(T::U32)) -> Void;
    "Commit text to the focused form control (IME input)."; blitzDocumentDispatchTextInput / blitz_document_dispatch_text_input (V(T::U32), V(T::String)) -> Void;
    "Return the currently focused node handle, or 0."; blitzDocumentGetActiveElement / blitz_document_get_active_element (V(T::U32)) -> U32;
    "Focus `node` in `doc`; returns true when the focus changed."; blitzDocumentSetFocus / blitz_document_set_focus (V(T::U32), V(T::U32)) -> Bool;
    "Blur the currently focused element."; blitzDocumentBlur / blitz_document_blur (V(T::U32)) -> Void;
    "Move focus to the next focusable node (reverse=1 moves backwards)."; blitzDocumentFocusNext / blitz_document_focus_next (V(T::U32), V(T::U32)) -> U32;
    "Hit-test viewport-relative CSS coordinates; returns the element handle or 0."; blitzDocumentElementFromPoint / blitz_document_element_from_point (V(T::U32), V(T::F32), V(T::F32)) -> U32;
    "Write a form control's value into `out`."; blitzNodeGetValue / blitz_node_get_value (V(T::U32), V(T::MutBytes)) -> I32;
    "Set a form control's value."; blitzNodeSetValue / blitz_node_set_value (V(T::U32), V(T::String)) -> Void;
    "Return whether a checkbox or radio input is checked."; blitzNodeGetChecked / blitz_node_get_checked (V(T::U32)) -> Bool;
    "Set a checkbox or radio input's checkedness."; blitzNodeSetChecked / blitz_node_set_checked (V(T::U32), V(T::Bool)) -> Void;
    "Write the document URL into `out`."; blitzDocumentUrl / blitz_document_url (V(T::U32), V(T::MutBytes)) -> I32;
    "Set the viewport scroll offset in CSS pixels."; blitzDocumentScroll / blitz_document_scroll (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Write viewport scroll [x, y] as 2 f64 into `out`."; blitzDocumentScrollOffset / blitz_document_scroll_offset (V(T::U32), V(T::MutBytes)) -> Bool;

    "Queue one animation-frame callback; returns a non-zero request ID."; blitzWindowRequestAnimationFrame / blitz_window_request_animation_frame (V(T::U32)) -> U32;
    "Cancel a pending animation-frame request by ID."; blitzWindowCancelAnimationFrame / blitz_window_cancel_animation_frame (V(T::U32), V(T::U32)) -> Void;
    "Dispatch due animation-frame callbacks; returns the count delivered."; blitzWindowRunAnimationFrame / blitz_window_run_animation_frame (V(T::U32), V(T::F64)) -> U32;
    "Open an OS window titled `title` with `width` x `height` client area."; blitzWindowOpen / blitz_window_open (V(T::String), V(T::U32), V(T::U32)) -> U32;
    "Update the OS window title (mirrors `document.title`)."; blitzWindowSetTitle / blitz_window_set_title (V(T::U32), V(T::String)) -> I32;
    "Update the OS window icon from PNG or ICO bytes (mirrors the HTML link rel=icon)."; blitzWindowSetIcon / blitz_window_set_icon (V(T::U32), V(T::MutBytes)) -> I32;
    "Set the OS window caption color (0xRRGGBB) and theme (-1 auto, 0 light, 1 dark), mirroring meta theme-color and color-scheme."; blitzWindowSetTheme / blitz_window_set_theme (V(T::U32), V(T::U32), V(T::I32)) -> I32;
    "Set OS window frame flags (bit 0 custom titlebar, bit 1 rounded corners)."; blitzWindowSetFrame / blitz_window_set_frame (V(T::U32), V(T::U32)) -> I32;
    "Perform an OS window action (0 close, 1 minimize, 2 toggle maximize, 3 drag)."; blitzWindowAction / blitz_window_action (V(T::U32), V(T::U32)) -> I32;
    "Render `doc` and present the RGBA8 frame into the OS window."; blitzWindowPresent / blitz_window_present (V(T::U32), V(T::U32)) -> I32;
    "Drain OS window events into the attached document; returns 1 if open, 0 if closed."; blitzWindowPoll / blitz_window_poll (V(T::U32)) -> I32;
    "Close the OS window and release its GUI thread."; blitzWindowClose / blitz_window_close (V(T::U32)) -> Void;

    "Write the node's tag name into `out`."; blitzNodeTag / blitz_node_tag (V(T::U32), V(T::MutBytes)) -> I32;
    "Write the node's `id` attribute into `out`."; blitzNodeId / blitz_node_id (V(T::U32), V(T::MutBytes)) -> I32;
    "Write the node's text content into `out`."; blitzNodeText / blitz_node_text (V(T::U32), V(T::MutBytes)) -> I32;
    "Replace the node's text content."; blitzNodeSetText / blitz_node_set_text (V(T::U32), V(T::String)) -> Void;
    "Write the node's serialized inner HTML into `out`."; blitzNodeInnerHtml / blitz_node_inner_html (V(T::U32), V(T::MutBytes)) -> I32;
    "Replace the node's inner HTML."; blitzNodeSetInnerHtml / blitz_node_set_inner_html (V(T::U32), V(T::String)) -> Void;
    "Write an attribute value into `out`."; blitzNodeGetAttribute / blitz_node_get_attribute (V(T::U32), V(T::String), V(T::MutBytes)) -> I32;
    "Set an attribute on the node."; blitzNodeSetAttribute / blitz_node_set_attribute (V(T::U32), V(T::String), V(T::String)) -> Void;
    "Remove an attribute from the node."; blitzNodeRemoveAttribute / blitz_node_remove_attribute (V(T::U32), V(T::String)) -> Void;
    "Set an inline style property."; blitzNodeSetStyle / blitz_node_set_style (V(T::U32), V(T::String), V(T::String)) -> Void;
    "Remove an inline style property."; blitzNodeRemoveStyle / blitz_node_remove_style (V(T::U32), V(T::String)) -> Void;
    "Write a computed style property value into `out`."; blitzNodeComputedStyle / blitz_node_computed_style (V(T::U32), V(T::String), V(T::MutBytes)) -> I32;
    "Return the parent node handle, or 0."; blitzNodeParent / blitz_node_parent (V(T::U32)) -> U32;
    "Return the first child node handle, or 0."; blitzNodeFirstChild / blitz_node_first_child (V(T::U32)) -> U32;
    "Return the last child node handle, or 0."; blitzNodeLastChild / blitz_node_last_child (V(T::U32)) -> U32;
    "Return the previous sibling node handle, or 0."; blitzNodePreviousSibling / blitz_node_previous_sibling (V(T::U32)) -> U32;
    "Return the next sibling node handle, or 0."; blitzNodeNextSibling / blitz_node_next_sibling (V(T::U32)) -> U32;
    "Create an element in `doc`."; blitzNodeCreateElement / blitz_node_create_element (V(T::U32), V(T::String)) -> U32;
    "Create a text node in `doc`."; blitzNodeCreateText / blitz_node_create_text (V(T::U32), V(T::String)) -> U32;
    "Create a comment node in `doc`."; blitzNodeCreateComment / blitz_node_create_comment (V(T::U32), V(T::String)) -> U32;
    "Append `child` to `parent`."; blitzNodeAppendChild / blitz_node_append_child (V(T::U32), V(T::U32)) -> Void;
    "Insert `child` before `before` under `parent` (0 appends)."; blitzNodeInsertBefore / blitz_node_insert_before (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Remove `child` from `parent`."; blitzNodeRemoveChild / blitz_node_remove_child (V(T::U32), V(T::U32)) -> Void;
    "Deep-clone a node."; blitzNodeClone / blitz_node_clone (V(T::U32)) -> U32;
    "Write layout bounds [x, y, width, height] as 4 f32 into `out`."; blitzNodeBounds / blitz_node_bounds (V(T::U32), V(T::MutBytes)) -> Bool;
    "Write layout metrics [x, y, width, height, client_width, client_height, scroll_width, scroll_height, scroll_left, scroll_top, offset_left, offset_top] as 12 f64 into `out`."; blitzNodeLayoutMetrics / blitz_node_layout_metrics (V(T::U32), V(T::MutBytes)) -> Bool;
    "Enable or disable Blitz's native resize observation for `node`."; blitzNodeObserveResize / blitz_node_observe_resize (V(T::U32), V(T::Bool)) -> Void;
    "Scroll an element to an absolute offset in CSS pixels."; blitzNodeScrollTo / blitz_node_scroll_to (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Scroll the viewport so an element is visible (block/inline: 0=start, 1=center, 2=end, 3=nearest)."; blitzNodeScrollIntoView / blitz_node_scroll_into_view (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Return true if the node is an element."; blitzNodeIsElement / blitz_node_is_element (V(T::U32)) -> Bool;
    "Return true if the node is a text node."; blitzNodeIsText / blitz_node_is_text (V(T::U32)) -> Bool;
    "Register a retained DOM event listener on `node` for `event`."; blitzNodeAddEventListener / blitz_node_add_event_listener (V(T::U32), V(T::String), Cb(CallbackId::Listener), Ctx(CallbackId::Listener)) -> Void;
    "Remove the retained DOM event listener registered on `node` for `event`."; blitzNodeRemoveEventListener / blitz_node_remove_event_listener (V(T::U32), V(T::String)) -> Void;
    "Register a retained DOM event listener with capture flag (0=bubble, 1=capture)."; blitzNodeAddEventListenerEx / blitz_node_add_event_listener_ex (V(T::U32), V(T::String), Cb(CallbackId::Listener), Ctx(CallbackId::Listener), V(T::U32)) -> Void;
    "Remove retained DOM event listeners on `node` for `event` in the given phase (0=bubble, 1=capture)."; blitzNodeRemoveEventListenerEx / blitz_node_remove_event_listener_ex (V(T::U32), V(T::String), V(T::U32)) -> Void;

    // --- Canvas 2D ---
    "Create a Canvas 2D surface."; blitzCanvasCreate / blitz_canvas_create (V(T::U32), V(T::U32)) -> U32;
    "Destroy a Canvas 2D surface."; blitzCanvasDestroy / blitz_canvas_destroy (V(T::U32)) -> Void;
    "Return canvas width."; blitzCanvasGetWidth / blitz_canvas_get_width (V(T::U32)) -> U32;
    "Return canvas height."; blitzCanvasGetHeight / blitz_canvas_get_height (V(T::U32)) -> U32;
    "Set canvas width (clears the canvas)."; blitzCanvasSetWidth / blitz_canvas_set_width (V(T::U32), V(T::U32)) -> Void;
    "Set canvas height (clears the canvas)."; blitzCanvasSetHeight / blitz_canvas_set_height (V(T::U32), V(T::U32)) -> Void;
    "Resize the canvas (clears the canvas)."; blitzCanvasResize / blitz_canvas_resize (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Attach a canvas surface to a DOM node."; blitzCanvasAttach / blitz_canvas_attach (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Rasterize and publish the canvas bitmap."; blitzCanvasFlush / blitz_canvas_flush (V(T::U32)) -> I32;
    "Read the entire canvas as RGBA8 pixels."; blitzCanvasGetPixels / blitz_canvas_get_pixels (V(T::U32), V(T::MutBytes)) -> I32;
    "Save the drawing state."; blitzCanvasSave / blitz_canvas_save (V(T::U32)) -> Void;
    "Restore the drawing state."; blitzCanvasRestore / blitz_canvas_restore (V(T::U32)) -> Void;
    "Reset all drawing state."; blitzCanvasReset / blitz_canvas_reset (V(T::U32)) -> Void;
    "Set fillStyle to a solid color."; blitzCanvasSetFillColor / blitz_canvas_set_fill_color (V(T::U32), V(T::F32), V(T::F32), V(T::F32), V(T::F32)) -> Void;
    "Set fillStyle to a gradient."; blitzCanvasSetFillGradient / blitz_canvas_set_fill_gradient (V(T::U32), V(T::U32)) -> Void;
    "Set fillStyle to a pattern."; blitzCanvasSetFillPattern / blitz_canvas_set_fill_pattern (V(T::U32), V(T::U32)) -> Void;
    "Set strokeStyle to a solid color."; blitzCanvasSetStrokeColor / blitz_canvas_set_stroke_color (V(T::U32), V(T::F32), V(T::F32), V(T::F32), V(T::F32)) -> Void;
    "Set strokeStyle to a gradient."; blitzCanvasSetStrokeGradient / blitz_canvas_set_stroke_gradient (V(T::U32), V(T::U32)) -> Void;
    "Set strokeStyle to a pattern."; blitzCanvasSetStrokePattern / blitz_canvas_set_stroke_pattern (V(T::U32), V(T::U32)) -> Void;
    "Set globalAlpha."; blitzCanvasSetGlobalAlpha / blitz_canvas_set_global_alpha (V(T::U32), V(T::F32)) -> Void;
    "Set globalCompositeOperation by index."; blitzCanvasSetCompositeOp / blitz_canvas_set_composite_op (V(T::U32), V(T::U32)) -> Void;
    "Set lineWidth."; blitzCanvasSetLineWidth / blitz_canvas_set_line_width (V(T::U32), V(T::F64)) -> Void;
    "Set lineCap."; blitzCanvasSetLineCap / blitz_canvas_set_line_cap (V(T::U32), V(T::U32)) -> Void;
    "Set lineJoin."; blitzCanvasSetLineJoin / blitz_canvas_set_line_join (V(T::U32), V(T::U32)) -> Void;
    "Set miterLimit."; blitzCanvasSetMiterLimit / blitz_canvas_set_miter_limit (V(T::U32), V(T::F64)) -> Void;
    "Set line dash pattern as comma-separated lengths."; blitzCanvasSetLineDash / blitz_canvas_set_line_dash (V(T::U32), V(T::String)) -> Void;
    "Set lineDashOffset."; blitzCanvasSetLineDashOffset / blitz_canvas_set_line_dash_offset (V(T::U32), V(T::F64)) -> Void;
    "Set shadowBlur."; blitzCanvasSetShadowBlur / blitz_canvas_set_shadow_blur (V(T::U32), V(T::F64)) -> Void;
    "Set shadowColor."; blitzCanvasSetShadowColor / blitz_canvas_set_shadow_color (V(T::U32), V(T::F32), V(T::F32), V(T::F32), V(T::F32)) -> Void;
    "Set shadowOffsetX."; blitzCanvasSetShadowOffsetX / blitz_canvas_set_shadow_offset_x (V(T::U32), V(T::F64)) -> Void;
    "Set shadowOffsetY."; blitzCanvasSetShadowOffsetY / blitz_canvas_set_shadow_offset_y (V(T::U32), V(T::F64)) -> Void;
    "Set the CSS font shorthand."; blitzCanvasSetFont / blitz_canvas_set_font (V(T::U32), V(T::String)) -> Void;
    "Set textAlign."; blitzCanvasSetTextAlign / blitz_canvas_set_text_align (V(T::U32), V(T::U32)) -> Void;
    "Set textBaseline."; blitzCanvasSetTextBaseline / blitz_canvas_set_text_baseline (V(T::U32), V(T::U32)) -> Void;
    "Set imageSmoothingEnabled."; blitzCanvasSetImageSmoothingEnabled / blitz_canvas_set_image_smoothing_enabled (V(T::U32), V(T::Bool)) -> Void;
    "Translate the current transform."; blitzCanvasTranslate / blitz_canvas_translate (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Rotate the current transform."; blitzCanvasRotate / blitz_canvas_rotate (V(T::U32), V(T::F64)) -> Void;
    "Scale the current transform."; blitzCanvasScale / blitz_canvas_scale (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Multiply the current transform by (a..f)."; blitzCanvasTransform / blitz_canvas_transform (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Replace the current transform with (a..f)."; blitzCanvasSetTransform / blitz_canvas_set_transform (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Reset the transform to identity."; blitzCanvasResetTransform / blitz_canvas_reset_transform (V(T::U32)) -> Void;
    "Write the 6 f64 transform coefficients into `out`."; blitzCanvasGetTransform / blitz_canvas_get_transform (V(T::U32), V(T::MutBytes)) -> I32;
    "Create a linear gradient."; blitzCanvasCreateLinearGradient / blitz_canvas_create_linear_gradient (V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> U32;
    "Create a radial gradient between two circles."; blitzCanvasCreateRadialGradient / blitz_canvas_create_radial_gradient (V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> U32;
    "Create a conic gradient (angles in radians)."; blitzCanvasCreateConicGradient / blitz_canvas_create_conic_gradient (V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> U32;
    "Add a color stop to a gradient."; blitzCanvasGradientAddColorStop / blitz_canvas_gradient_add_color_stop (V(T::U32), V(T::F32), V(T::F32), V(T::F32), V(T::F32), V(T::F32)) -> Void;
    "Destroy a gradient."; blitzCanvasGradientDestroy / blitz_canvas_gradient_destroy (V(T::U32)) -> Void;
    "Create a pattern from a canvas and repetition mode."; blitzCanvasPatternCreate / blitz_canvas_pattern_create (V(T::U32), V(T::String)) -> U32;
    "Destroy a pattern."; blitzCanvasPatternDestroy / blitz_canvas_pattern_destroy (V(T::U32)) -> Void;
    "Set a pattern's DOMMatrix transform."; blitzCanvasPatternSetTransform / blitz_canvas_pattern_set_transform (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Clear a rectangle to transparent."; blitzCanvasClearRect / blitz_canvas_clear_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Fill a rectangle."; blitzCanvasFillRect / blitz_canvas_fill_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Stroke a rectangle."; blitzCanvasStrokeRect / blitz_canvas_stroke_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Begin a new path."; blitzCanvasBeginPath / blitz_canvas_begin_path (V(T::U32)) -> Void;
    "Close the current subpath."; blitzCanvasClosePath / blitz_canvas_close_path (V(T::U32)) -> Void;
    "Move the pen to (x, y)."; blitzCanvasMoveTo / blitz_canvas_move_to (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Append a line to (x, y)."; blitzCanvasLineTo / blitz_canvas_line_to (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Append a cubic Bezier."; blitzCanvasBezierCurveTo / blitz_canvas_bezier_curve_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a quadratic Bezier."; blitzCanvasQuadraticCurveTo / blitz_canvas_quadratic_curve_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a circular arc."; blitzCanvasArc / blitz_canvas_arc (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::Bool)) -> Void;
    "Append an arc tangent to two lines."; blitzCanvasArcTo / blitz_canvas_arc_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append an elliptical arc."; blitzCanvasEllipse / blitz_canvas_ellipse (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::Bool)) -> Void;
    "Append a rectangle subpath."; blitzCanvasRect / blitz_canvas_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a rounded rectangle subpath."; blitzCanvasRoundRect / blitz_canvas_round_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::String)) -> Void;
    "Fill the current path."; blitzCanvasFill / blitz_canvas_fill (V(T::U32), V(T::U32)) -> Void;
    "Stroke the current path."; blitzCanvasStroke / blitz_canvas_stroke (V(T::U32)) -> Void;
    "Clip to the current path."; blitzCanvasClip / blitz_canvas_clip (V(T::U32), V(T::U32)) -> Void;
    "Test if (x, y) is inside the current path."; blitzCanvasIsPointInPath / blitz_canvas_is_point_in_path (V(T::U32), V(T::F64), V(T::F64), V(T::U32)) -> Bool;
    "Test if (x, y) is inside the stroked path."; blitzCanvasIsPointInStroke / blitz_canvas_is_point_in_stroke (V(T::U32), V(T::F64), V(T::F64)) -> Bool;
    "Fill text at (x, y)."; blitzCanvasFillText / blitz_canvas_fill_text (V(T::U32), V(T::String), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Stroke text at (x, y)."; blitzCanvasStrokeText / blitz_canvas_stroke_text (V(T::U32), V(T::String), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Measure text; writes 5 f32 metrics into `out`."; blitzCanvasMeasureText / blitz_canvas_measure_text (V(T::U32), V(T::String), V(T::MutBytes)) -> I32;
    "Draw another canvas (or a sub-rectangle) into this canvas."; blitzCanvasDrawImage / blitz_canvas_draw_image (V(T::U32), V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Read a rectangle of RGBA8 pixels into `out`."; blitzCanvasGetImageData / blitz_canvas_get_image_data (V(T::U32), V(T::I32), V(T::I32), V(T::I32), V(T::I32), V(T::MutBytes)) -> I32;
    "Write RGBA8 pixels at (x, y)."; blitzCanvasPutImageData / blitz_canvas_put_image_data (V(T::U32), V(T::MutBytes), V(T::I32), V(T::I32), V(T::I32), V(T::I32)) -> Void;
    "Create a Path2D, optionally from an SVG path string."; blitzCanvasPathCreate / blitz_canvas_path_create (V(T::String)) -> U32;
    "Destroy a Path2D."; blitzCanvasPathDestroy / blitz_canvas_path_destroy (V(T::U32)) -> Void;
    "Start a new subpath in a Path2D."; blitzCanvasPathMoveTo / blitz_canvas_path_move_to (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Append a line to a Path2D."; blitzCanvasPathLineTo / blitz_canvas_path_line_to (V(T::U32), V(T::F64), V(T::F64)) -> Void;
    "Append a cubic Bezier to a Path2D."; blitzCanvasPathBezierCurveTo / blitz_canvas_path_bezier_curve_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a quadratic Bezier to a Path2D."; blitzCanvasPathQuadraticCurveTo / blitz_canvas_path_quadratic_curve_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a circular arc to a Path2D."; blitzCanvasPathArc / blitz_canvas_path_arc (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::Bool)) -> Void;
    "Append an arc tangent to two lines to a Path2D."; blitzCanvasPathArcTo / blitz_canvas_path_arc_to (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append an elliptical arc to a Path2D."; blitzCanvasPathEllipse / blitz_canvas_path_ellipse (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::Bool)) -> Void;
    "Append a closed rectangle to a Path2D."; blitzCanvasPathRect / blitz_canvas_path_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Append a rounded rectangle to a Path2D."; blitzCanvasPathRoundRect / blitz_canvas_path_round_rect (V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::String)) -> Void;
    "Close the current subpath of a Path2D."; blitzCanvasPathClose / blitz_canvas_path_close (V(T::U32)) -> Void;
    "Append one Path2D transformed by (a..f) into another."; blitzCanvasPathAddPath / blitz_canvas_path_add_path (V(T::U32), V(T::U32), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64), V(T::F64)) -> Void;
    "Fill a Path2D."; blitzCanvasFillPath / blitz_canvas_fill_path (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Stroke a Path2D."; blitzCanvasStrokePath / blitz_canvas_stroke_path (V(T::U32), V(T::U32)) -> Void;
    "Clip to a Path2D."; blitzCanvasClipPath / blitz_canvas_clip_path (V(T::U32), V(T::U32), V(T::U32)) -> Void;
    "Test whether (x, y) is inside a Path2D."; blitzCanvasIsPointInPath2D / blitz_canvas_is_point_in_path2d (V(T::U32), V(T::U32), V(T::F64), V(T::F64), V(T::U32)) -> Bool;
    "Test whether (x, y) is inside the stroked outline of a Path2D."; blitzCanvasIsPointInStroke2D / blitz_canvas_is_point_in_stroke2d (V(T::U32), V(T::U32), V(T::F64), V(T::F64)) -> Bool;

    "Override file dialog results with a JSON array of paths (empty string restores the native dialog)."; blitzSetFileDialogResult / blitz_set_file_dialog_result (V(T::String)) -> Void;
    "Register in-memory bytes for a virtual selected file path."; blitzRegisterVirtualFile / blitz_register_virtual_file (V(T::String), V(T::MutBytes)) -> Void;
    "Open the native file picker for a file input node; returns the number of chosen files."; blitzNodeOpenFileDialog / blitz_node_open_file_dialog (V(T::U32), V(T::U32), V(T::String)) -> U32;
    "Return the number of files selected on a file input node."; blitzNodeGetFileCount / blitz_node_get_file_count (V(T::U32)) -> U32;
    "Write the UTF-8 path of selected file `b` into `c`; returns byte count or negative error."; blitzNodeGetFilePath / blitz_node_get_file_path (V(T::U32), V(T::U32), V(T::MutBytes)) -> I32;
    "Write metadata (size f64, last-modified ms f64) of selected file `b` into `c`."; blitzNodeGetFileMeta / blitz_node_get_file_meta (V(T::U32), V(T::U32), V(T::MutBytes)) -> Bool;
    "Read the bytes of selected file `b` into `c`; returns byte count or negative error."; blitzNodeReadFile / blitz_node_read_file (V(T::U32), V(T::U32), V(T::MutBytes)) -> I32;
    "Clear the selected files on a file input node."; blitzNodeClearFiles / blitz_node_clear_files (V(T::U32)) -> Void;
    "Submit a form (including selected file entries) via the async HTTP bridge."; blitzDocumentSubmitForm / blitz_document_submit_form (V(T::U32), V(T::U32), V(T::U32)) -> U32;
    "Serialize a form as JSON without sending the request."; blitzDocumentSerializeForm / blitz_document_serialize_form (V(T::U32), V(T::U32), V(T::U32), V(T::MutBytes)) -> I32;
    "Reset a form's controls and file inputs."; blitzDocumentResetForm / blitz_document_reset_form (V(T::U32), V(T::U32)) -> Void;
    "Export a form's data set as JSON entries (file bytes hex-encoded)."; blitzDocumentFormEntries / blitz_document_form_entries (V(T::U32), V(T::U32), V(T::U32), V(T::MutBytes)) -> I32;
    "Dispatch a named cancelable/bubbling event on a node through the DOM event queue."; blitzDocumentDispatchEvent / blitz_document_dispatch_event (V(T::U32), V(T::U32), V(T::String), V(T::U32)) -> Void;

    "Register the retained async network-request callback for `engine` (enabled 0 clears it)."; blitzSetNetworkCallback / blitz_set_network_callback (V(T::U32), Cb(CallbackId::NetworkRequest), Ctx(CallbackId::NetworkRequest), V(T::U32)) -> Void;
    "Register the retained fetch-response delivery callback for `engine`."; blitzSetFetchResponseCallback / blitz_set_fetch_response_callback (V(T::U32), Cb(CallbackId::FetchResponse), Ctx(CallbackId::FetchResponse)) -> Void;
    "Start an async HTTP fetch; returns a request ID whose response is pumped via the fetch callback."; blitzDocumentFetchStart / blitz_document_fetch_start (V(T::U32), V(T::String), V(T::String), V(T::String), V(T::MutBytes)) -> U32;
    "Abort an in-flight fetch request."; blitzDocumentFetchAbort / blitz_document_fetch_abort (V(T::U32), V(T::U32)) -> Void;
    "Deliver an HTTP fetch response from any thread (status 0 means network error, body carries the message)."; blitzDocumentFetchComplete / blitz_document_fetch_complete (V(T::U32), V(T::U32), V(T::U32), V(T::String), V(T::MutBytes)) -> Void;
    "Deliver a fetch network error from any thread."; blitzDocumentFetchFail / blitz_document_fetch_fail (V(T::U32), V(T::U32), V(T::String)) -> Void;
    "Drain completed fetch responses for `doc`, returning the number delivered."; blitzDocumentDrainFetches / blitz_document_drain_fetches (V(T::U32)) -> U32;
}

#[derive(Serialize)]
struct ManifestFunction {
    name: &'static str,
    symbol: &'static str,
    params: Vec<serde_json::Value>,
    returns: &'static str,
}

#[derive(Serialize)]
struct Manifest {
    ffi_format: u32,
    functions: Vec<ManifestFunction>,
    libraries: Vec<String>,
    system_libraries: Vec<String>,
}

fn callback_context(id: CallbackId) -> serde_json::Value {
    serde_json::json!({ "context": id.as_str() })
}

/// Generate the `ffi.json` manifest consumed by `scriptc build --ffi`.
///
/// `libraries` are archive/object paths relative to the manifest directory,
/// typically `["../../target/release/libblitz_capi.a"]`.
pub fn ffi_manifest(libraries: &[String], system_libraries: &[String]) -> String {
    let functions = BINDINGS
        .iter()
        .map(|b| {
            let params = b
                .params
                .iter()
                .map(|p| match p {
                    Param::Value(ty) => serde_json::Value::String(ty.as_str().into()),
                    Param::Callback(id) => {
                        let mut list: Vec<serde_json::Value> = id
                            .params()
                            .iter()
                            .map(|ty| serde_json::Value::String(ty.as_str().into()))
                            .collect();
                        list.push(callback_context(*id));
                        serde_json::json!({
                            "callback": {
                                "id": id.as_str(),
                                "params": list,
                                "returns": id.returns().as_str(),
                                "lifetime": "retained"
                            }
                        })
                    }
                    Param::Context(id) => callback_context(*id),
                })
                .collect();
            ManifestFunction {
                name: b.ts_name,
                symbol: b.symbol,
                params,
                returns: b.returns.as_str(),
            }
        })
        .collect();

    let manifest = Manifest {
        ffi_format: FFI_FORMAT,
        functions,
        libraries: libraries.to_vec(),
        system_libraries: system_libraries.to_vec(),
    };
    format!("{}\n", serde_json::to_string_pretty(&manifest).unwrap())
}

/// Generate the TypeScript declarations matching [`BINDINGS`].
pub fn typescript_declarations() -> String {
    let mut out = String::from(
        "// Generated by blitz-capi. Do not edit by hand.\n\
         // Pair with ffi.json when building with `scriptc build --ffi ffi.json`.\n\n",
    );
    for id in [
        CallbackId::Event,
        CallbackId::Listener,
        CallbackId::Log,
        CallbackId::Redraw,
        CallbackId::AnimationFrame,
        CallbackId::Resource,
        CallbackId::Layout,
        CallbackId::NetworkRequest,
        CallbackId::FetchResponse,
    ] {
        let params: Vec<String> = id
            .params()
            .iter()
            .enumerate()
            .map(|(i, ty)| format!("arg{i}: {}", ty.ts_type()))
            .collect();
        let params = params.join(", ");
        out.push_str(&format!(
            "type {} = ({params}) => {};\n\n",
            id.c_type(),
            id.returns().ts_type()
        ));
    }
    for b in BINDINGS {
        let mut names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"].iter();
        let params: Vec<String> = b
            .params
            .iter()
            .filter_map(|p| match p {
                Param::Value(ty) => Some(format!(
                    "{}: {}",
                    names.next().unwrap_or(&"arg"),
                    ty.ts_type()
                )),
                Param::Callback(id) => Some(format!("callback: {}", id.c_type())),
                Param::Context(_) => None,
            })
            .collect();
        out.push_str(&format!(
            "/** {} */\ndeclare function {}({}): {};\n",
            b.doc,
            b.ts_name,
            params.join(", "),
            b.returns.ts_type()
        ));
    }
    out
}

/// Generate `include/blitz.h`.
pub fn c_header() -> String {
    let mut out = String::from(
        "/* Generated by blitz-capi. Do not edit by hand. */\n\
         #ifndef BLITZ_CAPI_H\n\
         #define BLITZ_CAPI_H\n\n\
         #include <stdbool.h>\n\
         #include <stddef.h>\n\
         #include <stdint.h>\n\n\
         #ifdef __cplusplus\n\
         extern \"C\" {\n\
         #endif\n\n\
         #define BLITZ_ABI_VERSION 2\n\n",
    );
    for id in [
        CallbackId::Event,
        CallbackId::Listener,
        CallbackId::Log,
        CallbackId::Redraw,
        CallbackId::AnimationFrame,
        CallbackId::Resource,
        CallbackId::Layout,
        CallbackId::NetworkRequest,
        CallbackId::FetchResponse,
    ] {
        let mut params: Vec<String> = id
            .params()
            .iter()
            .enumerate()
            .map(|(i, ty)| ty.c_params(&format!("arg{i}")))
            .collect();
        params.push("void *ctx".to_string());
        out.push_str(&format!(
            "typedef {} (*{})( {} );\n",
            id.returns().c_type(),
            id.c_type(),
            params.join(", ")
        ));
    }
    out.push('\n');
    for b in BINDINGS {
        let mut names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"].iter();
        let params: Vec<String> = b
            .params
            .iter()
            .map(|p| match p {
                Param::Value(ty) => ty.c_params(names.next().unwrap_or(&"arg")),
                Param::Callback(id) => format!("{} callback", id.c_type()),
                Param::Context(_) => "void *ctx".to_string(),
            })
            .collect();
        out.push_str(&format!(
            "{} {}({});\n",
            b.returns.c_type(),
            b.symbol,
            if params.is_empty() {
                "void".to_string()
            } else {
                params.join(", ")
            }
        ));
    }
    out.push_str(
        "\n#ifdef __cplusplus\n\
         }\n\
         #endif\n\n\
         #endif /* BLITZ_CAPI_H */\n",
    );
    out
}
