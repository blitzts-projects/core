//! Document-level C ABI exports.

use std::ffi::c_void;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyrender::ImageRenderer;
use blitz_dom::{DocumentConfig, UserAgentStylesheet};
use blitz_html::{HtmlDocument, HtmlProvider};
use blitz_traits::events::{
    BlitzImeEvent, BlitzKeyEvent, BlitzPointerEvent, BlitzWheelDelta, BlitzWheelEvent,
    BlitzWheelPhase, BlitzWheelSource, DomEvent, DomEventData, EventDispatchSource, KeyState,
    PointerCoords, UiEvent, UiEventData,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use blitz_traits::time::Timestamp;
use keyboard_types::{Code, Key, Location, Modifiers, NamedKey};

use crate::c_fn;
use crate::events::{drive_events, flush_events};
use crate::state::{
    Callback, DocumentState, ERR_BUFFER_TOO_SMALL, ERR_NOT_FOUND, ERR_RENDER_FAILED, Handle,
    LayoutFn, emit_redraw, in_str, mark_layout_reason, out_slice, with_state, write_bytes,
};

fn default_config(
    net_provider: Option<Arc<dyn blitz_traits::net::NetProvider>>,
) -> DocumentConfig {
    DocumentConfig {
        viewport: Some(Viewport::new(800, 600, 1.0, ColorScheme::Light)),
        base_url: Some("http://localhost/".to_string()),
        shell_provider: Some(crate::file::dialog_provider()),
        html_parser_provider: Some(Arc::new(HtmlProvider) as _),
        net_provider,
        ..Default::default()
    }
}

fn resource_provider(
    engine: Handle,
    doc: Handle,
) -> Option<Arc<dyn blitz_traits::net::NetProvider>> {
    with_state(|s| {
        s.engines
            .get(&engine)
            .and_then(|e| e.resource_callback)
            .map(|cb| crate::net::provider_from_callback(cb, doc))
    })
}

c_fn! {
    /// Parse HTML into a document owned by `engine`.
    blitz_document_from_html(engine: Handle, html_ptr: *const u8, html_len: usize) -> Handle {
        let Some(html) = (unsafe { in_str(html_ptr, html_len) }) else {
            return 0;
        };
        let handle = crate::state::next_doc_handle();
        let cfg = default_config(resource_provider(engine, handle));
        let doc = HtmlDocument::from_html(html, cfg).into_inner();
        let handle = with_state(|s| {
            s.engines
                .get_mut(&engine)
                .map(|e| {
                    e.docs.insert(handle, DocumentState::new(engine, doc, None));
                    handle
                })
                .unwrap_or(0)
        });
        if handle != 0 {
            crate::form::ensure_document_file_inputs(handle);
        }
        handle
    }
}

c_fn! {
    /// Parse XML/XHTML into a document owned by `engine`.
    blitz_document_from_xml(engine: Handle, xml_ptr: *const u8, xml_len: usize) -> Handle {
        let Some(xml) = (unsafe { in_str(xml_ptr, xml_len) }) else {
            return 0;
        };
        let handle = crate::state::next_doc_handle();
        let cfg = default_config(resource_provider(engine, handle));
        let doc = HtmlDocument::from_xml(xml, cfg).into_inner();
        let handle = with_state(|s| {
            s.engines
                .get_mut(&engine)
                .map(|e| {
                    e.docs.insert(handle, DocumentState::new(engine, doc, None));
                    handle
                })
                .unwrap_or(0)
        });
        if handle != 0 {
            crate::form::ensure_document_file_inputs(handle);
        }
        handle
    }
}

c_fn! {
    /// Destroy a document.
    blitz_document_destroy(doc: Handle) -> () {
        with_state(|s| {
            for engine in s.engines.values_mut() {
                if engine.docs.remove(&doc).is_some() {
                    break;
                }
            }
        });
    }
}

c_fn! {
    /// Set the base URL used to resolve relative resource URLs.
    blitz_document_set_base_url(doc: Handle, url_ptr: *const u8, url_len: usize) -> () {
        let Some(url) = (unsafe { in_str(url_ptr, url_len) }) else {
            return;
        };
        with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                ds.doc.set_base_url(url);
                ds.url = Some(url.to_string());
            }
        });
    }
}

c_fn! {
    /// Set the document viewport (width, height, device scale).
    blitz_document_set_viewport(doc: Handle, width: f32, height: f32, scale: f32) -> () {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return;
        }
        let engine = with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                let mut viewport = ds.doc.viewport_mut();
                viewport.window_size = (width as u32, height as u32);
                viewport.hidpi_scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
                return Some(ds.engine);
            }
            None
        });
        if let Some(engine) = engine {
            mark_layout_reason(engine, crate::abi::LAYOUT_REASON_VIEWPORT);
        }
    }
}

c_fn! {
    /// Write viewport `[width, height, scale]` as 3 f32 into `out`.
    blitz_document_viewport(doc: Handle, out: *mut u8, cap: usize) -> bool {
        if cap < 12 {
            return false;
        }
        let values = with_state(|s| find_doc(s, doc).map(|ds| {
            let v = ds.doc.viewport();
            [v.window_size.0 as f32, v.window_size.1 as f32, v.scale()]
        }));
        let Some(values) = values else {
            return false;
        };
        // SAFETY: caller promised `out` has at least `cap >= 12` writable bytes.
        let bytes = unsafe { out_slice(out, 12) };
        for (i, value) in values.iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_ne_bytes());
        }
        true
    }
}

c_fn! {
    /// Resolve style and layout for a frame at `now_ms`, dispatching queued events.
    blitz_document_resolve(doc: Handle, now_ms: f64) -> () {
        let target = with_state(|s| find_doc(s, doc).map(|ds| (ds.engine, ds.doc.id())));
        let Some((engine, _)) = target else {
            return;
        };
        // Run frame callbacks before flushing canvases and resolving layout so
        // DOM/Canvas mutations from rAF are visible in this same frame.
        crate::frame::run_animation_frames(
            engine,
            if now_ms > 0.0 { now_ms } else { crate::state::now_ms() },
        );
        crate::canvas::flush_all_canvases();
        let now = Timestamp::from_duration(Duration::from_secs_f64(
            (now_ms.max(0.0) / 1000.0).min(86400.0),
        ));
        with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                ds.doc.resolve_frame(now);
            }
        });
        drive_events(engine, doc, |d| d.flush_pending_events());
        flush_events();

        // Push one layout notification only when Blitz reports a real resize,
        // viewport change or scroll, or when an observer explicitly requested
        // frame-level position checks. Idle frames with only resize observers
        // deliver nothing.
        let (reason, owner) = with_state(|s| {
            let pending = if let Some(e) = s.engines.get_mut(&engine) {
                let r = e.pending_layout_reason;
                e.pending_layout_reason = 0;
                r
            } else {
                0
            };
            let Some(ds) = find_doc(s, doc) else {
                return (0, 0);
            };
            (pending | (ds.layout_watch_mask & crate::abi::LAYOUT_REASON_FRAME), ds.engine)
        });
        if reason == 0 || owner == 0 {
            return;
        }
        let layout_cb = with_state(|s| s.engines.get(&owner).and_then(|e| e.layout_callback));
        if let Some(cb) = layout_cb {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                (cb.func)(doc, reason, cb.ctx);
            }));
        }
    }
}

c_fn! {
    /// Register the retained layout-changed callback for `engine`.
    blitz_set_layout_callback(
        engine: Handle,
        func: Option<LayoutFn>,
        ctx: *mut c_void,
    ) -> () {
        if let Some(func) = func {
            with_state(|s| {
                if let Some(e) = s.engines.get_mut(&engine) {
                    e.layout_callback = Some(Callback { func, ctx });
                }
            });
        }
    }
}

c_fn! {
    /// Enable or disable layout-changed notifications for `doc`.
    blitz_document_watch_layout(doc: Handle, mask: u32) -> () {
        with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                ds.layout_watch_mask = mask;
            }
        });
    }
}

c_fn! {
    /// Flush pending events; returns true if any were dispatched.
    blitz_document_poll(doc: Handle) -> bool {
        let target = with_state(|s| find_doc(s, doc).map(|ds| (ds.engine, ds.doc.has_pending_events())));
        let Some((engine, pending)) = target else {
            return false;
        };
        if !pending {
            return false;
        }
        drive_events(engine, doc, |d| d.flush_pending_events());
        flush_events();
        true
    }
}

#[cfg(feature = "cpu-render")]
pub(crate) fn render_rgba(doc: Handle) -> Result<(u32, u32, Vec<u8>), i32> {
    crate::canvas::flush_all_canvases();
    let (w, h) = with_state(|s| find_doc(s, doc).map(|ds| ds.doc.viewport().window_size))
        .ok_or(ERR_NOT_FOUND)?;
    if w == 0 || h == 0 || w > u16::MAX as u32 || h > u16::MAX as u32 {
        return Err(ERR_RENDER_FAILED);
    }
    let needed = (w as usize).saturating_mul(h as usize).saturating_mul(4);
    let mut rgba = vec![0u8; needed];
    with_state(|s| {
        let Some(ds) = find_doc(s, doc) else {
            return Err(ERR_NOT_FOUND);
        };
        let mut renderer = anyrender_vello_cpu::VelloCpuImageRenderer::new(w, h);
        renderer.render(
            |scene| blitz_paint::paint_scene(scene, &mut ds.doc, 1.0, w, h, 0, 0),
            &mut rgba,
        );
        Ok((w, h, rgba))
    })
}

c_fn! {
    /// Render the resolved document into `out` as RGBA8; returns byte count.
    blitz_document_render(doc: Handle, out: *mut u8, cap: usize) -> i32 {
        #[cfg(not(feature = "cpu-render"))]
        {
            let _ = (doc, out, cap);
            return ERR_RENDER_FAILED;
        }
        #[cfg(feature = "cpu-render")]
        {
            let (w, h) = with_state(|s| {
                find_doc(s, doc).map(|ds| ds.doc.viewport().window_size)
            })
            .unwrap_or((0, 0));
            if w == 0 || h == 0 || w > u16::MAX as u32 || h > u16::MAX as u32 {
                return ERR_RENDER_FAILED;
            }
            let needed = (w as usize).saturating_mul(h as usize).saturating_mul(4);
            if out.is_null() || cap < needed {
                return ERR_BUFFER_TOO_SMALL;
            }
            match render_rgba(doc) {
                Ok((_, _, rgba)) => {
                    unsafe { out_slice(out, needed) }.copy_from_slice(&rgba);
                    needed as i32
                }
                Err(err) => err,
            }
        }
    }
}

c_fn! {
    /// Render `doc` and write a PNG file at `path`.
    blitz_document_save_png(doc: Handle, path_ptr: *const u8, path_len: usize) -> i32 {
        #[cfg(not(feature = "cpu-render"))]
        {
            let _ = (doc, path_ptr, path_len);
            return ERR_RENDER_FAILED;
        }
        #[cfg(feature = "cpu-render")]
        {
            let Some(path) = (unsafe { in_str(path_ptr, path_len) }) else {
                return ERR_NOT_FOUND;
            };
            let Ok((w, h, rgba)) = render_rgba(doc) else {
                return ERR_RENDER_FAILED;
            };
            if let Some(parent) = Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let Ok(file) = std::fs::File::create(path) else {
                return ERR_RENDER_FAILED;
            };
            let mut encoder = png::Encoder::new(file, w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let Ok(mut writer) = encoder.write_header() else {
                return ERR_RENDER_FAILED;
            };
            if writer.write_image_data(&rgba).is_err() {
                return ERR_RENDER_FAILED;
            }
            let _ = writer.finish();
            rgba.len() as i32
        }
    }
}

c_fn! {
    /// Write document title into `out`.
    blitz_document_title(doc: Handle, out: *mut u8, cap: usize) -> i32 {
        let title = with_state(|s| {
            find_doc(s, doc)
                .and_then(|ds| ds.doc.find_title_node().map(|n| n.text_content()))
        });
        match title {
            Some(title) => write_bytes(title.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Return the document root node handle.
    blitz_document_root(doc: Handle) -> Handle {
        with_state(|s| find_doc(s, doc).map(|ds| ds.handle(ds.doc.root_node().id)).unwrap_or(0))
    }
}

c_fn! {
    /// Find an element by `id`.
    blitz_document_get_element_by_id(doc: Handle, id_ptr: *const u8, id_len: usize) -> Handle {
        let Some(id) = (unsafe { in_str(id_ptr, id_len) }) else {
            return 0;
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            match ds.doc.get_element_by_id(id) {
                Some(node) => ds.handle(node),
                None => 0,
            }
        })
    }
}

c_fn! {
    /// Find the first element matching a CSS selector.
    blitz_document_query_selector(doc: Handle, selector_ptr: *const u8, selector_len: usize) -> Handle {
        let Some(selector) = (unsafe { in_str(selector_ptr, selector_len) }) else {
            return 0;
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            match ds.doc.query_selector(selector) {
                Ok(Some(node)) => ds.handle(node),
                _ => 0,
            }
        })
    }
}

c_fn! {
    /// Parse HTML with an extra UA stylesheet appended to the cascade.
    blitz_document_from_html_with_css(
        engine: Handle,
        html_ptr: *const u8,
        html_len: usize,
        css_ptr: *const u8,
        css_len: usize,
    ) -> Handle {
        let (Some(html), Some(css)) = (
            unsafe { in_str(html_ptr, html_len) },
            unsafe { in_str(css_ptr, css_len) },
        ) else {
            return 0;
        };
        let handle = crate::state::next_doc_handle();
        let mut cfg = default_config(resource_provider(engine, handle));
        cfg.ua_stylesheets.push(UserAgentStylesheet::parse(css));
        let doc = HtmlDocument::from_html(html, cfg).into_inner();
        with_state(|s| {
            s.engines
                .get_mut(&engine)
                .map(|e| {
                    e.docs.insert(handle, DocumentState::new(engine, doc, None));
                    handle
                })
                .unwrap_or(0)
        })
    }
}

c_fn! {
    /// Synthesize a click on `node`.
    blitz_document_synthesize_click(doc: Handle, node: Handle) -> () {
        let target = with_state(|s| {
            let ds = find_doc(s, doc)?;
            let id = ds.id(node)?;
            let data = ds.doc.get_node(id)?.synthetic_click_event_data(Modifiers::empty());
            Some((ds.engine, DomEvent::new(
                id,
                DomEventData::Click(data),
                EventDispatchSource::Script,
                Timestamp::ZERO,
            )))
        });
        let Some((engine, event)) = target else {
            return;
        };
        drive_events(engine, doc, |d| d.handle_dom_event(event));
    }
}

fn key_event(code: u32, modifiers: u32, pressed: bool) -> BlitzKeyEvent {
    let key = match code {
        13 | 10 => Key::Named(NamedKey::Enter),
        27 => Key::Named(NamedKey::Escape),
        8 => Key::Named(NamedKey::Backspace),
        9 => Key::Named(NamedKey::Tab),
        37 => Key::Named(NamedKey::ArrowLeft),
        38 => Key::Named(NamedKey::ArrowUp),
        39 => Key::Named(NamedKey::ArrowRight),
        40 => Key::Named(NamedKey::ArrowDown),
        0 => Key::Named(NamedKey::Unidentified),
        c => Key::Character(
            char::from_u32(c)
                .map(|ch| ch.to_ascii_lowercase().to_string())
                .unwrap_or_default(),
        ),
    };
    BlitzKeyEvent {
        key,
        code: Code::Unidentified,
        modifiers: Modifiers::from_bits_truncate(modifiers),
        location: Location::Standard,
        is_auto_repeating: false,
        is_composing: false,
        state: if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        },
        text: None,
    }
}

c_fn! {
    /// Dispatch a key-down UI event.
    blitz_document_dispatch_key_down(doc: Handle, code: u32, modifiers: u32) -> () {
        let engine = with_state(|s| find_doc(s, doc).map(|ds| ds.engine));
        let Some(engine) = engine else {
            return;
        };
        let event = UiEvent::untimed(UiEventData::KeyDown(key_event(code, modifiers, true)));
        drive_events(engine, doc, |d| d.handle_ui_event(event));
    }
}

c_fn! {
    /// Dispatch a key-up UI event.
    blitz_document_dispatch_key_up(doc: Handle, code: u32, modifiers: u32) -> () {
        let engine = with_state(|s| find_doc(s, doc).map(|ds| ds.engine));
        let Some(engine) = engine else {
            return;
        };
        let event = UiEvent::untimed(UiEventData::KeyUp(key_event(code, modifiers, false)));
        drive_events(engine, doc, |d| d.handle_ui_event(event));
    }
}

fn pointer_event(x: f32, y: f32, button: u32, modifiers: u32) -> BlitzPointerEvent {
    BlitzPointerEvent {
        id: blitz_traits::events::BlitzPointerId::MOUSE,
        is_primary: true,
        coords: PointerCoords {
            page_x: x,
            page_y: y,
            screen_x: x,
            screen_y: y,
            client_x: x,
            client_y: y,
        },
        mods: Modifiers::from_bits_truncate(modifiers),
        button: match button {
            1 => blitz_traits::events::MouseEventButton::Auxiliary,
            2 => blitz_traits::events::MouseEventButton::Secondary,
            3 => blitz_traits::events::MouseEventButton::Fourth,
            4 => blitz_traits::events::MouseEventButton::Fifth,
            _ => blitz_traits::events::MouseEventButton::Main,
        },
        buttons: Default::default(),
        details: Default::default(),
        element: Default::default(),
        active_pointers: Default::default(),
    }
}

c_fn! {
    /// Dispatch a pointer UI event (kind: 1=down, 2=up, 3=move).
    blitz_document_dispatch_pointer(
        doc: Handle,
        kind: u32,
        x: f32,
        y: f32,
        button: u32,
        modifiers: u32,
    ) -> () {
        let engine = with_state(|s| find_doc(s, doc).map(|ds| ds.engine));
        let Some(engine) = engine else {
            return;
        };
        let data = pointer_event(x, y, button, modifiers);
        let ui = match kind {
            1 => UiEventData::PointerDown(data),
            2 => UiEventData::PointerUp(data),
            3 => UiEventData::PointerMove(data),
            _ => return,
        };
        drive_events(engine, doc, |d| d.handle_ui_event(UiEvent::untimed(ui)));
    }
}

c_fn! {
    /// Dispatch a wheel UI event (client coordinates, pixel deltas, modifiers).
    blitz_document_dispatch_wheel(
        doc: Handle,
        x: f32,
        y: f32,
        delta_x: f32,
        delta_y: f32,
        modifiers: u32,
    ) -> () {
        let engine = with_state(|s| find_doc(s, doc).map(|ds| ds.engine));
        let Some(engine) = engine else {
            return;
        };
        let data = BlitzWheelEvent {
            delta: BlitzWheelDelta::Pixels(delta_x as f64, delta_y as f64),
            phase: BlitzWheelPhase::Moved,
            source: BlitzWheelSource::Unknown,
            coords: PointerCoords {
                page_x: x,
                page_y: y,
                screen_x: x,
                screen_y: y,
                client_x: x,
                client_y: y,
            },
            buttons: Default::default(),
            mods: Modifiers::from_bits_truncate(modifiers),
            element: Default::default(),
        };
        drive_events(engine, doc, |d| {
            d.handle_ui_event(UiEvent::untimed(UiEventData::Wheel(data)))
        });
    }
}

c_fn! {
    /// Commit text to the focused form control (IME commit), generating the
    /// engine's `input`/`change` events and updating the text editor.
    blitz_document_dispatch_text_input(doc: Handle, text_ptr: *const u8, text_len: usize) -> () {
        let Some(text) = (unsafe { in_str(text_ptr, text_len) }) else {
            return;
        };
        let target = with_state(|s| {
            let ds = find_doc(s, doc)?;
            let id = ds.doc.get_focussed_node_id()?;
            let handle = ds.handle(id);
            Some((ds.engine, id, handle))
        });
        let Some((engine, id, handle)) = target else {
            return;
        };
        let event = DomEvent::new(
            id,
            DomEventData::Ime(BlitzImeEvent::Commit(text.to_string())),
            EventDispatchSource::Script,
            Timestamp::ZERO,
        );
        let _ = handle;
        drive_events(engine, doc, |d| d.handle_dom_event(event));
    }
}

c_fn! {
    /// Return the focused node handle, or 0 when no element is focused.
    blitz_document_get_active_element(doc: Handle) -> Handle {
        with_state(|s| {
            let ds = find_doc(s, doc)?;
            let id = ds.doc.get_focussed_node_id()?;
            let node = ds.doc.get_node(id)?;
            let el = node.data.downcast_element()?;
            if el.name.local.to_string() == "html" {
                return Some(0);
            }
            Some(ds.handle(id))
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Focus `node` in `doc`; returns true when the focus changed.
    blitz_document_set_focus(doc: Handle, node: Handle) -> bool {
        let target = with_state(|s| {
            let ds = find_doc(s, doc)?;
            let id = ds.id(node)?;
            Some((ds.engine, id))
        });
        let Some((engine, id)) = target else {
            return false;
        };
        let changed = with_state(|s| {
            find_doc(s, doc)
                .map(|ds| ds.doc.set_focus_to(id))
                .unwrap_or(false)
        });
        flush_events();
        emit_redraw(engine, doc);
        changed
    }
}

c_fn! {
    /// Blur the currently focused element by focusing the document root.
    blitz_document_blur(doc: Handle) -> () {
        let target = with_state(|s| {
            let ds = find_doc(s, doc)?;
            let root = ds.doc.root_node().id;
            Some((ds.engine, root))
        });
        let Some((engine, root)) = target else {
            return;
        };
        with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                ds.doc.set_focus_to(root);
            }
        });
        flush_events();
        emit_redraw(engine, doc);
    }
}

c_fn! {
    /// Move focus to the next focusable node (reverse=1 moves backwards).
    /// Returns the newly focused handle, or 0 if none.
    blitz_document_focus_next(doc: Handle, reverse: u32) -> Handle {
        let target = with_state(|s| {
            let ds = find_doc(s, doc)?;
            let id = if reverse != 0 {
                ds.doc.focus_prev_node()
            } else {
                ds.doc.focus_next_node()
            }?;
            Some((ds.engine, ds.handle(id)))
        });
        let Some((engine, handle)) = target else {
            return 0;
        };
        flush_events();
        emit_redraw(engine, doc);
        handle
    }
}

c_fn! {
    blitz_document_element_from_point(doc: Handle, x: f32, y: f32) -> Handle {
        with_state(|s| {
            let ds = find_doc(s, doc)?;
            let node_id = ds.doc.element_from_point(x, y)?;
            Some(ds.handle(node_id))
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Write the document URL into `out`.
    blitz_document_url(doc: Handle, out: *mut u8, cap: usize) -> i32 {
        let url = with_state(|s| find_doc(s, doc).and_then(|ds| ds.url.clone()));
        match url {
            Some(url) => write_bytes(url.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Set the viewport scroll offset in CSS pixels.
    blitz_document_scroll(doc: Handle, x: f64, y: f64) -> () {
        with_state(|s| {
            if let Some(ds) = find_doc(s, doc) {
                ds.doc.set_viewport_scroll(blitz_dom::Point { x, y });
            }
        });
    }
}

c_fn! {
    /// Write viewport scroll `[x, y]` as 2 f64 into `out`.
    blitz_document_scroll_offset(doc: Handle, out: *mut u8, cap: usize) -> bool {
        if cap < 16 {
            return false;
        }
        let offset = with_state(|s| find_doc(s, doc).map(|ds| ds.doc.viewport_scroll()));
        let Some(offset) = offset else {
            return false;
        };
        // SAFETY: caller promised `out` has at least `cap >= 16` writable bytes.
        let bytes = unsafe { out_slice(out, 16) };
        bytes[0..8].copy_from_slice(&offset.x.to_ne_bytes());
        bytes[8..16].copy_from_slice(&offset.y.to_ne_bytes());
        true
    }
}

pub(crate) fn find_doc(s: &mut crate::state::State, doc: Handle) -> Option<&mut DocumentState> {
    for engine in s.engines.values_mut() {
        if let Some(ds) = engine.docs.get_mut(&doc) {
            return Some(ds);
        }
    }
    None
}
