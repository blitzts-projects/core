//! C ABI for the Blitz browser engine.
//!
//! Blitz is built as a native library (`libblitz_capi.a` / `libblitz_capi.so`)
//! so that a `scriptc`-compiled program with `main` is the executable subject:
//! scriptc calls `blitz_*` through `--ffi ffi.json`, and Blitz delivers DOM
//! events back to scriptc through retained callbacks.
//!
//! All calls must happen on the thread that created the engine (see
//! [`state`]). Strings are UTF-8 `(const uint8_t *, size_t)` spans; string and
//! numeric results are written into caller-owned buffers, so no ownership or
//! allocator crosses the boundary.
//!
//! # Usage
//!
//! 1. Build the native library: `cargo build -p blitz-capi --release`.
//! 2. Generate `include/blitz.h`, `blitz.d.ts` and `ffi.json`:
//!    `cargo run -p blitz-capi --example gen_bindings`.
//!    The manifest's `libraries` entry points at `target/release/libblitz_capi.a`.
//! 3. Compile a `scriptc` program with a `main` function against the manifest:
//!    `scriptc build main.ts --ffi ffi.json -o app`. The resulting binary is
//!    the executable subject and links Blitz as a C ABI library.
//!
//! See `examples/scriptc-app/main.ts` for a full program that parses HTML,
//! resolves layout, synthesizes a click, handles it in a retained callback,
//! mutates the DOM and renders to an RGBA buffer.

mod abi;
mod canvas;
mod document;
mod events;
mod fetch;
mod form;
mod file;
mod frame;
mod net;
mod node;
mod state;
mod window;

pub use abi::{BINDINGS, STATIC_LIB_RELATIVE, c_header, ffi_manifest, typescript_declarations};
pub use canvas::*;
pub use document::*;
pub use fetch::*;
pub use file::*;
pub use form::*;
pub use frame::*;
pub use net::*;
pub use node::*;

use std::ffi::c_void;

use state::{Callback, Handle, State, with_state};

/// Wrap every C ABI export so no Rust panic can unwind across the FFI boundary.
macro_rules! c_fn {
    ($(#[$meta:meta])* $name:ident ( $($arg:ident : $ty:ty),* $(,)? ) -> $ret:ty $body:block) => {
        $(#[$meta])*
        #[unsafe(no_mangle)]
        #[allow(clippy::not_unsafe_ptr_arg_deref)]
        pub extern "C" fn $name( $($arg: $ty),* ) -> $ret {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| $body)) {
                Ok(value) => value,
                Err(_) => {
                    crate::state::emit_log(concat!("blitz-capi: panic in ", stringify!($name)));
                    <$ret>::default()
                }
            }
        }
    };
}
pub(crate) use c_fn;

c_fn! {
    /// Return the C ABI version.
    blitz_abi_version() -> u32 {
        abi::ABI_VERSION
    }
}

c_fn! {
    /// Create an engine bound to the calling thread.
    blitz_engine_create() -> Handle {
        with_state(State::insert_engine)
    }
}

c_fn! {
    /// Destroy an engine and all documents owned by it.
    blitz_engine_destroy(engine: Handle) -> () {
        with_state(|s| {
            s.engines.remove(&engine);
        });
    }
}

c_fn! {
    /// Register the retained engine-level DOM event callback.
    blitz_set_event_callback(
        engine: Handle,
        func: Option<extern "C" fn(Handle, Handle, Handle, *const u8, usize, f32, f32, u32, u32, *mut c_void)>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.event_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

c_fn! {
    /// Register the retained log callback.
    blitz_set_log_callback(
        engine: Handle,
        func: Option<extern "C" fn(*const u8, usize, *mut c_void)>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.log_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

c_fn! {
    /// Register the retained redraw-request callback.
    blitz_set_redraw_callback(
        engine: Handle,
        func: Option<extern "C" fn(Handle, *mut c_void)>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.redraw_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

c_fn! {
    /// Open a native OS window titled `title` with `width` x `height` client area.
    blitz_window_open(title_ptr: *const u8, title_len: usize, width: u32, height: u32) -> Handle {
        window::window_open(title_ptr, title_len, width, height)
    }
}

c_fn! {
    /// Update the OS window title (mirrors `document.title`).
    blitz_window_set_title(window: Handle, title_ptr: *const u8, title_len: usize) -> i32 {
        window::window_set_title(window, title_ptr, title_len)
    }
}

c_fn! {
    /// Update the OS window icon from PNG or ICO bytes (mirrors the HTML link rel=icon).
    blitz_window_set_icon(window: Handle, png_ptr: *const u8, png_len: usize) -> i32 {
        window::window_set_icon(window, png_ptr, png_len)
    }
}

c_fn! {
    /// Set the OS window caption color (0xRRGGBB) and theme (-1 auto, 0 light, 1 dark).
    blitz_window_set_theme(window: Handle, caption_rgb: u32, theme: i32) -> i32 {
        window::window_set_theme(window, caption_rgb, theme)
    }
}

c_fn! {
    /// Set OS window frame flags (bit 0 custom titlebar, bit 1 rounded corners).
    blitz_window_set_frame(window: Handle, flags: u32) -> i32 {
        window::window_set_frame(window, flags)
    }
}

c_fn! {
    /// Perform an OS window action (0 close, 1 minimize, 2 toggle maximize, 3 drag).
    blitz_window_action(window: Handle, action: u32) -> i32 {
        window::window_action(window, action)
    }
}

c_fn! {
    /// Render `doc` and present the RGBA8 frame into the OS window.
    blitz_window_present(window: Handle, doc: Handle) -> i32 {
        window::window_present(window, doc)
    }
}

c_fn! {
    /// Drain OS window events into the attached document; returns 1 if open, 0 if closed.
    blitz_window_poll(window: Handle) -> i32 {
        window::window_poll(window)
    }
}

c_fn! {
    /// Close the OS window and release its GUI thread.
    blitz_window_close(window: Handle) -> () {
        window::window_close(window)
    }
}
