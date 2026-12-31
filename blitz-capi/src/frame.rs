//! Animation frame scheduling (`requestAnimationFrame` / `cancelAnimationFrame`).
//!
//! `blitz-capi` has no event loop of its own: the host drives frames by calling
//! `blitz_document_resolve` (which dispatches due rAF callbacks before style/layout)
//! or `blitz_window_run_animation_frame` explicitly. All callbacks are delivered
//! through one retained `AnimationFrameFn` per engine, so a long-running animation
//! does not leak retained scriptc closures.

use std::ffi::c_void;

use crate::c_fn;
use crate::state::{AnimationFrameFn, Callback, Engine, Handle, now_ms, with_state};

/// Dispatch due animation-frame callbacks for `engine` at `timestamp_ms`.
///
/// The current batch is detached before invocation, so any `requestAnimationFrame`
/// called from within a callback is queued for the following frame. A callback
/// cancelled while the batch is running is skipped. `now_ms` must come from the
/// same monotonic clock as the caller's `performance.now()`.
pub(crate) fn run_animation_frames(engine: Handle, timestamp_ms: f64) -> u32 {
    let (batch, cb) = with_state(|s| {
        let Some(e) = s.engines.get_mut(&engine) else {
            return (Vec::new(), None);
        };
        let batch = e.take_animation_frame_batch();
        if batch.is_empty() {
            return (batch, None);
        }
        (batch, e.animation_frame_callback)
    });
    if batch.is_empty() {
        return 0;
    }

    let Some(cb) = cb else {
        with_state(|s| {
            if let Some(e) = s.engines.get_mut(&engine) {
                e.raf_running = false;
                e.raf_cancelled.clear();
            }
        });
        return 0;
    };

    let mut dispatched = 0;
    for id in batch {
        let cancelled = with_state(|s| {
            let Some(e) = s.engines.get_mut(&engine) else {
                return true;
            };
            let was_cancelled = e.raf_cancelled.remove(&id);
            if !was_cancelled {
                // Mark dispatched IDs so a late cancel of an already-run ID in
                // this same batch cannot affect anything else.
                dispatched += 1;
            }
            was_cancelled
        });
        if cancelled {
            continue;
        }
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (cb.func)(id, timestamp_ms, cb.ctx);
        }));
    }

    with_state(|s| {
        if let Some(e) = s.engines.get_mut(&engine) {
            e.raf_running = false;
        }
    });
    dispatched
}

c_fn! {
    /// Register the retained animation-frame callback for `engine`.
    blitz_set_animation_frame_callback(
        engine: Handle,
        func: Option<AnimationFrameFn>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.animation_frame_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

c_fn! {
    /// Queue one animation-frame callback; returns a non-zero request ID.
    blitz_window_request_animation_frame(engine: Handle) -> Handle {
        with_state(|s| {
            s.engines
                .get_mut(&engine)
                .map(Engine::request_animation_frame)
                .unwrap_or(0)
        })
    }
}

c_fn! {
    /// Cancel a pending animation-frame request by ID.
    blitz_window_cancel_animation_frame(engine: Handle, id: Handle) -> () {
        with_state(|s| {
            if let Some(e) = s.engines.get_mut(&engine) {
                e.cancel_animation_frame(id);
            }
        });
    }
}

c_fn! {
    /// Dispatch due animation-frame callbacks; returns the number delivered.
    blitz_window_run_animation_frame(engine: Handle, timestamp_ms: f64) -> u32 {
        run_animation_frames(engine, if timestamp_ms > 0.0 { timestamp_ms } else { now_ms() })
    }
}

c_fn! {
    /// Return monotonic milliseconds since the engine's clock origin.
    blitz_now() -> f64 {
        now_ms()
    }
}
