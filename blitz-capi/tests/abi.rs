//! Consistency checks and end-to-end tests for the C ABI.

use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use blitz_capi::*;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[test]
fn generated_bindings_are_up_to_date() {
    let header = std::fs::read_to_string(Path::new(ROOT).join("include/blitz.h")).unwrap();
    assert_eq!(header, c_header());

    let dts =
        std::fs::read_to_string(Path::new(ROOT).join("examples/scriptc-app/blitz.d.ts")).unwrap();
    assert_eq!(dts, typescript_declarations());

    let ffi =
        std::fs::read_to_string(Path::new(ROOT).join("examples/scriptc-app/ffi.json")).unwrap();
    assert_eq!(
        ffi,
        ffi_manifest(
            &[blitz_capi::STATIC_LIB_RELATIVE.into()],
            &[
                "pthread".into(),
                "dl".into(),
                "m".into(),
                "fontconfig".into()
            ],
        )
    );
}

#[test]
fn manifest_declares_every_binding() {
    let manifest = ffi_manifest(&["libblitz_capi.a".into()], &[]);
    let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    assert_eq!(parsed["ffi_format"], 6);
    let functions = parsed["functions"].as_array().unwrap();
    assert_eq!(functions.len(), BINDINGS.len());
    for (entry, binding) in functions.iter().zip(BINDINGS.iter()) {
        assert_eq!(entry["name"], binding.ts_name);
        assert_eq!(entry["symbol"], binding.symbol);
    }
}

#[test]
fn manifest_callbacks_match_c_signatures() {
    let manifest = ffi_manifest(&["libblitz_capi.a".into()], &[]);
    let parsed: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let valid_classes = [
        "f64",
        "f32",
        "bool",
        "u8",
        "i8",
        "u16",
        "i16",
        "u32",
        "i32",
        "i64",
        "u64",
        "pointer",
        "cstring",
        "string",
        "bytes",
        "mutable-bytes",
    ];

    for entry in parsed["functions"].as_array().unwrap() {
        let mut contexts: Vec<&str> = Vec::new();
        for param in entry["params"].as_array().unwrap() {
            if let Some(id) = param.get("context").and_then(|v| v.as_str()) {
                contexts.push(id);
            } else if let Some(cb) = param.get("callback") {
                let id = cb["id"].as_str().unwrap();
                let cb_params = cb["params"].as_array().unwrap();
                assert_eq!(cb_params.last().unwrap()["context"], id);
                for p in &cb_params[..cb_params.len() - 1] {
                    let ty = p.as_str().unwrap();
                    assert!(
                        valid_classes.contains(&ty),
                        "invalid callback param type {ty}"
                    );
                }
            } else {
                let ty = param.as_str().unwrap();
                assert!(valid_classes.contains(&ty), "invalid param type {ty}");
            }
        }
        // Each callback descriptor consumes one context slot in the outer signature.
        let callbacks = entry["params"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p.get("callback").is_some())
            .count();
        assert_eq!(contexts.len(), callbacks, "{}", entry["name"]);
    }
}

static EVENTS: AtomicUsize = AtomicUsize::new(0);
static REDRAWS: AtomicUsize = AtomicUsize::new(0);
static LOGS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn on_event(
    _engine: u32,
    _doc: u32,
    _node: u32,
    _name: *const u8,
    _len: usize,
    _x: f32,
    _y: f32,
    _key: u32,
    _mods: u32,
    _ctx: *mut c_void,
) {
    EVENTS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn on_redraw(_doc: u32, _ctx: *mut c_void) {
    REDRAWS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn on_log(_ptr: *const u8, _len: usize, _ctx: *mut c_void) {
    LOGS.fetch_add(1, Ordering::SeqCst);
}

fn read_out(mut f: impl FnMut(*mut u8, usize) -> i32) -> String {
    let mut buf = vec![0u8; 4096];
    let len = f(buf.as_mut_ptr(), buf.len());
    assert!(len >= 0, "expected string, got {len}");
    String::from_utf8(buf[..len as usize].to_vec()).unwrap()
}

#[test]
fn c_abi_drives_dom_events_and_render() {
    EVENTS.store(0, Ordering::SeqCst);
    REDRAWS.store(0, Ordering::SeqCst);
    LOGS.store(0, Ordering::SeqCst);

    assert_eq!(blitz_capi::blitz_abi_version(), 2);

    let engine = blitz_capi::blitz_engine_create();
    assert_ne!(engine, 0);
    blitz_capi::blitz_set_event_callback(engine, Some(on_event), std::ptr::null_mut());
    blitz_capi::blitz_set_redraw_callback(engine, Some(on_redraw), std::ptr::null_mut());
    blitz_capi::blitz_set_log_callback(engine, Some(on_log), std::ptr::null_mut());

    let html = b"<!doctype html><html><head><title>ABI</title></head><body style=\"background:red\"><h1 id=\"h\">Hi</h1><p id=\"b\" style=\"width:100px;height:40px\">Go</p></body></html>";
    let doc = blitz_capi::blitz_document_from_html(engine, html.as_ptr(), html.len());
    assert_ne!(doc, 0);

    let viewport = [800f32, 600.0, 1.0];
    blitz_capi::blitz_document_set_viewport(doc, viewport[0], viewport[1], viewport[2]);
    let mut vp = [0f32; 3];
    assert!(blitz_capi::blitz_document_viewport(
        doc,
        vp.as_mut_ptr().cast(),
        std::mem::size_of_val(&vp)
    ));
    assert_eq!(vp, viewport);

    blitz_capi::blitz_document_resolve(doc, 0.0);
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_document_title(doc, p, c)),
        "ABI"
    );

    let target = blitz_capi::blitz_document_get_element_by_id(doc, b"b".as_ptr(), 1);
    assert_ne!(target, 0);
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_tag(target, p, c)),
        "p"
    );
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_text(target, p, c)),
        "Go"
    );
    assert!(
        !read_out(|p, c| blitz_capi::blitz_node_computed_style(target, b"color".as_ptr(), 5, p, c))
            .is_empty(),
        "expected a computed color"
    );
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_computed_style(target, b"width".as_ptr(), 5, p, c)),
        "100px"
    );

    let mut bounds = [0f32; 4];
    assert!(blitz_capi::blitz_node_bounds(
        target,
        bounds.as_mut_ptr().cast(),
        std::mem::size_of_val(&bounds)
    ));
    assert_eq!(&bounds[2..], &[100.0, 40.0]);

    let before = EVENTS.load(Ordering::SeqCst);
    blitz_capi::blitz_document_synthesize_click(doc, target);
    assert!(EVENTS.load(Ordering::SeqCst) > before);
    let _ = REDRAWS.load(Ordering::SeqCst);
    assert_eq!(LOGS.load(Ordering::SeqCst), 0);

    let heading = blitz_capi::blitz_document_query_selector(doc, b"h1".as_ptr(), 2);
    assert_ne!(heading, 0);
    blitz_capi::blitz_node_set_text(heading, b"Changed".as_ptr(), 7);
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_text(heading, p, c)),
        "Changed"
    );
    blitz_capi::blitz_node_set_attribute(heading, b"data-x".as_ptr(), 6, b"42".as_ptr(), 2);
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_get_attribute(heading, b"data-x".as_ptr(), 6, p, c)),
        "42"
    );

    let mut pixels = vec![0u8; 800 * 600 * 4];
    let rendered = blitz_capi::blitz_document_render(doc, pixels.as_mut_ptr(), pixels.len());
    assert_eq!(rendered, pixels.len() as i32);
    assert!(pixels.iter().any(|&b| b != 0), "expected painted pixels");

    let png_path = std::env::temp_dir().join("blitz_capi_test.png");
    let png_name = png_path.to_string_lossy();
    assert_eq!(
        blitz_capi::blitz_document_save_png(doc, png_name.as_ptr(), png_name.len()),
        pixels.len() as i32
    );
    let png = std::fs::read(&png_path).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    std::fs::remove_file(&png_path).unwrap();

    blitz_capi::blitz_document_destroy(doc);
    blitz_capi::blitz_engine_destroy(engine);
}

#[test]
fn placeholder_and_repeating_gradient_render() {
    let engine = blitz_capi::blitz_engine_create();
    let html = b"<html><body style=\"background:#ffffff;margin:0;padding:20px\">\
<div style=\"width:200px;height:100px;background-image:radial-gradient(circle, #d8cebc 1px, transparent 1px);background-size:24px 24px\"></div>\
<input placeholder=\"Enter task name\" style=\"width:220px;height:40px;border:1px solid #cccccc;color:#2c3e50;font-size:16px;padding:0 8px;margin-top:20px\">\
</body></html>";
    let doc = blitz_capi::blitz_document_from_html(engine, html.as_ptr(), html.len());
    blitz_capi::blitz_document_set_viewport(doc, 300.0, 220.0, 1.0);
    blitz_capi::blitz_document_resolve(doc, 0.0);
    let mut pixels = vec![0u8; 300 * 220 * 4];
    let rendered = blitz_capi::blitz_document_render(doc, pixels.as_mut_ptr(), pixels.len());
    assert_eq!(rendered, pixels.len() as i32);

    let at = |x: usize, y: usize| -> (u8, u8, u8) {
        let i = (y * 300 + x) * 4;
        (pixels[i], pixels[i + 1], pixels[i + 2])
    };
    // Dots of #d8cebc (216, 206, 188) inside the 200x100 gradient div.
    let dots = (20..120)
        .flat_map(|y| (20..220).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (r, g, b) = at(x, y);
            r > 185 && r < 235 && g > 175 && g < 225 && b > 155 && b < 210
        })
        .count();
    assert!(dots > 20, "expected repeating radial-gradient dots, got {dots}");

    // Dark glyph pixels of the input's placeholder text.
    let glyphs = (140..180)
        .flat_map(|y| (28..200).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (r, g, b) = at(x, y);
            r < 180 && g < 180 && b < 180
        })
        .count();
    assert!(glyphs > 50, "expected placeholder glyphs, got {glyphs}");

    blitz_capi::blitz_document_destroy(doc);
    blitz_capi::blitz_engine_destroy(engine);
}

#[test]
fn buffer_too_small_is_reported() {
    let engine = blitz_capi::blitz_engine_create();
    let html = b"<title>0123456789</title>";
    let doc = blitz_capi::blitz_document_from_html(engine, html.as_ptr(), html.len());
    let mut tiny = [0u8; 2];
    assert_eq!(
        blitz_capi::blitz_document_title(doc, tiny.as_mut_ptr(), 2),
        -2
    );
    blitz_capi::blitz_document_destroy(doc);
    blitz_capi::blitz_engine_destroy(engine);
}

static DYNAMIC_CLICKS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn on_dynamic_click(
    _doc: u32,
    _target: u32,
    _current: u32,
    _name: *const u8,
    _len: usize,
    _x: f32,
    _y: f32,
    _key: u32,
    _mods: u32,
    _phase: u32,
    _button: u32,
    _delta_x: f32,
    _delta_y: f32,
    _ctx: *mut c_void,
) -> u32 {
    DYNAMIC_CLICKS.fetch_add(1, Ordering::SeqCst);
    0
}

#[test]
fn dynamic_node_creation_and_multiple_documents() {
    DYNAMIC_CLICKS.store(0, Ordering::SeqCst);
    let engine = blitz_capi::blitz_engine_create();

    // Multiple documents can coexist under one engine.
    let doc1 =
        blitz_capi::blitz_document_from_html(engine, b"<html><body></body></html>".as_ptr(), 25);
    let doc2 = blitz_capi::blitz_document_from_html(
        engine,
        b"<html><body><p id=\"x\">X</p></body></html>".as_ptr(),
        43,
    );
    assert_ne!(doc1, 0);
    assert_ne!(doc2, 0);
    assert_ne!(doc1, doc2);
    assert_ne!(
        blitz_capi::blitz_document_get_element_by_id(doc2, b"x".as_ptr(), 1),
        0
    );

    // Dynamically build a subtree in doc1 and attach it to body.
    let body = blitz_capi::blitz_document_query_selector(doc1, b"body".as_ptr(), 4);
    assert_ne!(body, 0);
    let div = blitz_capi::blitz_node_create_element(doc1, b"div".as_ptr(), 3);
    assert_ne!(div, 0);
    let text = blitz_capi::blitz_node_create_text(doc1, b"Hello".as_ptr(), 5);
    assert_ne!(text, 0);
    blitz_capi::blitz_node_append_child(div, text);
    blitz_capi::blitz_node_append_child(body, div);
    // Set attributes/styles after insertion so Blitz updates its id map and restyle state.
    blitz_capi::blitz_node_set_attribute(div, b"id".as_ptr(), 2, b"dyn".as_ptr(), 3);
    blitz_capi::blitz_node_set_style(div, b"width".as_ptr(), 5, b"80px".as_ptr(), 4);
    blitz_capi::blitz_node_set_style(div, b"height".as_ptr(), 6, b"20px".as_ptr(), 4);

    blitz_capi::blitz_node_add_event_listener(
        div,
        b"click".as_ptr(),
        5,
        Some(on_dynamic_click),
        std::ptr::null_mut(),
    );
    blitz_capi::blitz_document_resolve(doc1, 0.0);
    blitz_capi::blitz_document_synthesize_click(doc1, div);
    assert_eq!(DYNAMIC_CLICKS.load(Ordering::SeqCst), 1);

    assert_eq!(
        blitz_capi::blitz_document_query_selector(doc1, b"#dyn".as_ptr(), 4),
        div
    );
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_text(div, p, c)),
        "Hello"
    );
    // remove_attribute must use the same HTML namespace as set_attribute.
    blitz_capi::blitz_node_remove_attribute(div, b"id".as_ptr(), 2);
    let mut tiny = [0u8; 8];
    assert_eq!(
        blitz_capi::blitz_node_get_attribute(div, b"id".as_ptr(), 2, tiny.as_mut_ptr(), tiny.len()),
        -1
    );
    assert_eq!(
        blitz_capi::blitz_document_query_selector(doc1, b"#dyn".as_ptr(), 4),
        0
    );
    blitz_capi::blitz_node_set_attribute(div, b"id".as_ptr(), 2, b"dyn".as_ptr(), 3);
    let mut bounds = [0f32; 4];
    assert!(blitz_capi::blitz_node_bounds(
        div,
        bounds.as_mut_ptr().cast(),
        std::mem::size_of_val(&bounds)
    ));
    assert_eq!(&bounds[2..], &[80.0, 20.0]);

    // set_inner_html can also inject a subtree dynamically.
    blitz_capi::blitz_node_set_inner_html(div, b"<span>OK</span>".as_ptr(), 14);
    assert_eq!(
        read_out(|p, c| blitz_capi::blitz_node_inner_html(div, p, c)),
        "<span>OK</span>"
    );

    blitz_capi::blitz_document_destroy(doc1);
    blitz_capi::blitz_document_destroy(doc2);
    blitz_capi::blitz_engine_destroy(engine);
}

#[test]
fn canvas_2d_path_pattern_and_shadow() {
    let engine = blitz_engine_create();
    let html = b"<!doctype html><html><body style=\"margin:0\"></body></html>";
    let doc = blitz_document_from_html(engine, html.as_ptr(), html.len());
    let body = blitz_document_query_selector(doc, b"body".as_ptr(), 4);
    let node = blitz_node_create_element(doc, b"canvas".as_ptr(), 6);
    blitz_node_append_child(body, node);
    blitz_node_set_style(node, b"width".as_ptr(), 5, b"60px".as_ptr(), 4);
    blitz_node_set_style(node, b"height".as_ptr(), 6, b"60px".as_ptr(), 4);

    let canvas = blitz_canvas_create(60, 60);
    blitz_canvas_attach(canvas, doc, node);
    blitz_canvas_set_fill_color(canvas, 1.0, 0.0, 0.0, 1.0);
    blitz_canvas_fill_rect(canvas, 0.0, 0.0, 60.0, 60.0);

    // SVG Path2D with an even-odd hole.
    let svg = b"M10,10 h40 v40 h-40 Z M20,20 h20 v20 h-20 Z";
    let path = blitz_canvas_path_create(svg.as_ptr(), svg.len());
    assert_ne!(path, 0);
    assert!(blitz_canvas_is_point_in_path2d(canvas, path, 15.0, 30.0, 1));
    assert!(!blitz_canvas_is_point_in_path2d(
        canvas, path, 30.0, 30.0, 1
    ));
    assert!(blitz_canvas_is_point_in_path2d(canvas, path, 30.0, 30.0, 0));

    // Repeating 4x4 blue tile used as fill pattern for the ring.
    let tile = blitz_canvas_create(4, 4);
    blitz_canvas_set_fill_color(tile, 0.0, 0.0, 1.0, 1.0);
    blitz_canvas_fill_rect(tile, 0.0, 0.0, 4.0, 4.0);
    let pattern = blitz_canvas_pattern_create(tile, b"repeat".as_ptr(), 6);
    assert_ne!(pattern, 0);
    blitz_canvas_set_fill_pattern(canvas, pattern);
    blitz_canvas_fill_path(canvas, path, 1);
    blitz_canvas_pattern_set_transform(pattern, 1.0, 0.0, 0.0, 1.0, 2.0, 0.0);

    // Offset shadow cast by a green rectangle.
    blitz_canvas_set_shadow_color(canvas, 0.0, 0.0, 0.0, 1.0);
    blitz_canvas_set_shadow_offset_x(canvas, 4.0);
    blitz_canvas_set_shadow_offset_y(canvas, 4.0);
    blitz_canvas_set_shadow_blur(canvas, 0.0);
    blitz_canvas_set_fill_color(canvas, 0.0, 1.0, 0.0, 1.0);
    blitz_canvas_fill_rect(canvas, 2.0, 2.0, 8.0, 8.0);

    let mut pixels = vec![0u8; 60 * 60 * 4];
    assert_eq!(
        blitz_canvas_get_pixels(canvas, pixels.as_mut_ptr(), pixels.len()),
        60 * 60 * 4
    );
    let at = |x: usize, y: usize| {
        let i = (y * 60 + x) * 4;
        (pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3])
    };
    assert_eq!(at(30, 30), (255, 0, 0, 255)); // even-odd hole stays red
    assert_eq!(at(12, 30), (0, 0, 255, 255)); // ring wall uses blue pattern
    assert_eq!(at(4, 4), (0, 255, 0, 255)); // green rectangle
    assert!(at(12, 12).0 < 200); // dark shadow on red background

    blitz_canvas_path_destroy(path);
    blitz_canvas_pattern_destroy(pattern);
    blitz_canvas_destroy(tile);
    blitz_canvas_destroy(canvas);
    blitz_document_destroy(doc);
    blitz_engine_destroy(engine);
}

static FRAME_LOG: std::sync::Mutex<Vec<(u32, f64)>> = std::sync::Mutex::new(Vec::new());
static CANCEL_TARGET: AtomicUsize = AtomicUsize::new(0);
static REREGISTERED: AtomicUsize = AtomicUsize::new(0);
static MUTATED_NODE: AtomicUsize = AtomicUsize::new(0);

extern "C" fn on_animation_frame(id: u32, timestamp: f64, ctx: *mut c_void) {
    FRAME_LOG.lock().unwrap().push((id, timestamp));
    let engine = ctx as usize as u32;
    let cancel_target = CANCEL_TARGET.swap(0, Ordering::SeqCst) as u32;
    if cancel_target != 0 {
        blitz_capi::blitz_window_cancel_animation_frame(engine, cancel_target);
    }
    if REREGISTERED.swap(0, Ordering::SeqCst) != 0 {
        // Re-registering from inside a callback must target the NEXT frame.
        blitz_capi::blitz_window_request_animation_frame(engine);
    }
    let node = MUTATED_NODE.load(Ordering::SeqCst) as u32;
    if node != 0 {
        blitz_capi::blitz_node_set_text(node, b"updated in rAF".as_ptr(), "updated in rAF".len());
    }
}

#[test]
fn animation_frame_scheduling() {
    let engine = blitz_engine_create();
    let html = b"<!doctype html><html><body><div id=status>initial</div></body></html>";
    let doc = blitz_document_from_html(engine, html.as_ptr(), html.len());
    let status = blitz_document_get_element_by_id(doc, b"status".as_ptr(), 6);
    assert_ne!(status, 0);

    FRAME_LOG.lock().unwrap().clear();
    CANCEL_TARGET.store(0, Ordering::SeqCst);
    REREGISTERED.store(0, Ordering::SeqCst);
    MUTATED_NODE.store(0, Ordering::SeqCst);
    blitz_capi::blitz_set_animation_frame_callback(
        engine,
        Some(on_animation_frame),
        engine as *mut c_void,
    );

    let t0 = blitz_capi::blitz_now();
    assert!(t0 >= 0.0);
    assert!(blitz_capi::blitz_now() >= t0);

    // Queued requests dispatch in registration order; cancelled ones are skipped.
    let id1 = blitz_capi::blitz_window_request_animation_frame(engine);
    let id2 = blitz_capi::blitz_window_request_animation_frame(engine);
    let id3 = blitz_capi::blitz_window_request_animation_frame(engine);
    assert_ne!(id1, 0);
    assert!(id2 > id1 && id3 > id2);
    blitz_capi::blitz_window_cancel_animation_frame(engine, id2);
    assert_eq!(
        blitz_capi::blitz_window_run_animation_frame(engine, 1000.0),
        2
    );
    assert_eq!(
        *FRAME_LOG.lock().unwrap(),
        vec![(id1, 1000.0), (id3, 1000.0)]
    );

    // Cancellation issued from a running callback suppresses the rest of the batch.
    FRAME_LOG.lock().unwrap().clear();
    let id4 = blitz_capi::blitz_window_request_animation_frame(engine);
    let id5 = blitz_capi::blitz_window_request_animation_frame(engine);
    CANCEL_TARGET.store(id5 as usize, Ordering::SeqCst);
    assert_eq!(
        blitz_capi::blitz_window_run_animation_frame(engine, 1016.0),
        1
    );
    assert_eq!(*FRAME_LOG.lock().unwrap(), vec![(id4, 1016.0)]);

    // Re-registering from inside a callback queues for the following frame.
    FRAME_LOG.lock().unwrap().clear();
    REREGISTERED.store(1, Ordering::SeqCst);
    let _trigger = blitz_capi::blitz_window_request_animation_frame(engine);
    assert_eq!(
        blitz_capi::blitz_window_run_animation_frame(engine, 1032.0),
        1
    );
    assert_eq!(
        blitz_capi::blitz_window_run_animation_frame(engine, 1048.0),
        1
    );
    let log = FRAME_LOG.lock().unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].1, 1032.0);
    assert_eq!(log[1].1, 1048.0);
    assert_ne!(log[0].0, log[1].0);
    drop(log);

    // `blitz_document_resolve` dispatches rAF before resolving style/layout.
    FRAME_LOG.lock().unwrap().clear();
    MUTATED_NODE.store(status as usize, Ordering::SeqCst);
    let id6 = blitz_capi::blitz_window_request_animation_frame(engine);
    blitz_capi::blitz_document_resolve(doc, 2000.0);
    assert_eq!(*FRAME_LOG.lock().unwrap(), vec![(id6, 2000.0)]);
    let mut text = [0u8; 64];
    let len = blitz_capi::blitz_node_text(status, text.as_mut_ptr(), text.len());
    assert_eq!(&text[..len as usize], b"updated in rAF");

    blitz_capi::blitz_document_destroy(doc);
    blitz_capi::blitz_engine_destroy(engine);
}

#[test]
fn svg_camel_case_attributes_are_normalized() {
    let engine = blitz_capi::blitz_engine_create();
    let html = b"<html><body style=\"background:#ffffff;margin:0\"></body></html>";
    let doc = blitz_capi::blitz_document_from_html(engine, html.as_ptr(), html.len());
    blitz_capi::blitz_document_set_viewport(doc, 120.0, 120.0, 1.0);
    let body = blitz_capi::blitz_document_query_selector(doc, b"body".as_ptr(), 4);

    let svg_ns = b"http://www.w3.org/2000/svg";
    let svg = blitz_capi::blitz_node_create_element_ns(
        doc,
        svg_ns.as_ptr(),
        svg_ns.len(),
        b"svg".as_ptr(),
        3,
    );
    let path = blitz_capi::blitz_node_create_element_ns(
        doc,
        svg_ns.as_ptr(),
        svg_ns.len(),
        b"path".as_ptr(),
        4,
    );
    assert_ne!(svg, 0);
    assert_ne!(path, 0);
    blitz_capi::blitz_node_set_attribute(svg, b"width".as_ptr(), 5, b"120".as_ptr(), 3);
    blitz_capi::blitz_node_set_attribute(svg, b"height".as_ptr(), 6, b"120".as_ptr(), 3);
    blitz_capi::blitz_node_set_attribute(svg, b"viewBox".as_ptr(), 7, b"0 0 120 120".as_ptr(), 11);
    blitz_capi::blitz_node_set_attribute(
        svg,
        b"stroke".as_ptr(),
        6,
        b"rgb(44, 62, 80)".as_ptr(),
        15,
    );
    blitz_capi::blitz_node_set_attribute(path, b"d".as_ptr(), 1, b"M10 60 L110 60".as_ptr(), 14);
    // React/JSX camelCase spelling must map to the SVG `stroke-width` attribute.
    blitz_capi::blitz_node_set_attribute(path, b"strokeWidth".as_ptr(), 11, b"20".as_ptr(), 2);
    blitz_capi::blitz_node_append_child(svg, path);
    blitz_capi::blitz_node_append_child(body, svg);

    blitz_capi::blitz_document_resolve(doc, 0.0);
    let mut pixels = vec![0u8; 120 * 120 * 4];
    assert_eq!(
        blitz_capi::blitz_document_render(doc, pixels.as_mut_ptr(), pixels.len()),
        pixels.len() as i32
    );
    let at = |x: usize, y: usize| -> (u8, u8, u8) {
        let i = (y * 120 + x) * 4;
        (pixels[i], pixels[i + 1], pixels[i + 2])
    };
    assert_eq!(at(60, 60), (44, 62, 80), "camelCase strokeWidth must paint a 20px stroke");
    assert_eq!(at(60, 52), (44, 62, 80));
    assert_eq!(at(60, 20), (255, 255, 255));

    blitz_capi::blitz_document_destroy(doc);
    blitz_capi::blitz_engine_destroy(engine);
}
