//! Headless Boa backend runner for Blitz.
//!
//! The Boa backend is the alternative to the `scriptc` backend: instead of
//! AOT-compiling TS through a C ABI, it executes a standard browser JS bundle
//! with Blitz's `blitz-vibey-script` (Boa) runtime on top of `blitz-dom`.
//!
//! Usage:
//!   blitz-boa-runner dist/index.html [--budget-ms 5000] [--max-ticks 200]
//!                                   [--dump-dom] [--json report.json]
//!
//! The HTML must reference its scripts with relative URLs (e.g. build with
//! `vite build --base ./`) so the default `file:` fetcher can resolve them.

mod ffi;
mod ffi_main;

use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{env, fs, path::PathBuf, process};

use blitz_dom::{BaseDocument, Document as _, DocumentConfig, NodeId};
use blitz_html::HtmlProvider;
use blitz_vibey_script::ScriptDocument;
use url::Url;

/// Web globals/polyfills for the Boa backend (counterpart to @blitzts/dom/globals).
/// Installed once before any document script runs.
const WEB_COMPAT_SHIM: &str = include_str!("../globals.js");

struct Options {
    mode: String,
    ffi: Option<PathBuf>,
    lib: Option<PathBuf>,
    import_map: Option<PathBuf>,
    entry: Option<PathBuf>,
    ticks: usize,
    html: PathBuf,
    budget: Duration,
    max_ticks: usize,
    dump_dom: bool,
    dump_errors: usize,
    shim: bool,
    json: Option<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut args = env::args().skip(1);
    let mut mode = "ffi".to_string();
    let mut ffi = None;
    let mut lib = None;
    let mut import_map = None;
    let mut entry = None;
    let mut ticks = 200usize;
    let mut html = None;
    // Enough virtual time for startup splash release (4s cap) + lazy feature
    // prefetch and two rAF frames; small bundles finish much sooner.
    let mut budget_ms = 60000u64;
    let mut max_ticks = 1000usize;
    let mut dump_dom = false;
    let mut dump_errors = 30usize;
    let mut shim = true;
    let mut json = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--budget-ms" => {
                budget_ms = args
                    .next()
                    .ok_or("--budget-ms requires a value")?
                    .parse()
                    .map_err(|_| "invalid --budget-ms")?;
            }
            "--max-ticks" => {
                max_ticks = args
                    .next()
                    .ok_or("--max-ticks requires a value")?
                    .parse()
                    .map_err(|_| "invalid --max-ticks")?;
            }
            "--dump-errors" => {
                dump_errors = args
                    .next()
                    .ok_or("--dump-errors requires a value")?
                    .parse()
                    .map_err(|_| "invalid --dump-errors")?;
            }
            "--mode" => mode = args.next().ok_or("--mode requires a value")?,
            "--ffi" => ffi = Some(PathBuf::from(args.next().ok_or("--ffi requires a value")?)),
            "--lib" => lib = Some(PathBuf::from(args.next().ok_or("--lib requires a value")?)),
            "--import-map" => import_map = Some(PathBuf::from(args.next().ok_or("--import-map requires a value")?)),
            "--entry" => entry = Some(PathBuf::from(args.next().ok_or("--entry requires a value")?)),
            "--ticks" => {
                ticks = args
                    .next()
                    .ok_or("--ticks requires a value")?
                    .parse()
                    .map_err(|_| "invalid --ticks")?;
            }
            "--dump-dom" => dump_dom = true,
            "--no-shim" => shim = false,
            "--json" => json = Some(PathBuf::from(args.next().ok_or("--json requires a value")?)),
            "--help" | "-h" => {
                println!(
                    "Usage (FFI backend, default):\n  blitz-boa-runner --entry <main.js> [--ffi ffi.json] [--lib libblitz_capi.so] [--import-map map.json] [--ticks N]\n\nUsage (Web DOM backend):\n  blitz-boa-runner --mode web <index.html> [--budget-ms N] [--max-ticks N] [--dump-dom] [--json <path>]"
                );
                process::exit(0);
            }
            other if other.starts_with("--") => return Err(format!("unknown option: {other}")),
            other => {
                if html.is_some() {
                    return Err("only one HTML entry is supported".into());
                }
                html = Some(PathBuf::from(other));
            }
        }
    }

    Ok(Options {
        mode,
        ffi,
        lib,
        import_map,
        entry,
        ticks,
        html: html.unwrap_or_default(),
        budget: Duration::from_millis(budget_ms),
        max_ticks,
        dump_dom,
        dump_errors,
        shim,
        json,
    })
}

fn main() {
    let opts = parse_args().unwrap_or_else(|e| {
        eprintln!("blitz-boa-runner: {e}");
        process::exit(2);
    });
    if opts.mode == "ffi" {
        let entry = opts.entry.clone().unwrap_or_else(|| {
            eprintln!("blitz-boa-runner: --entry <file.js> is required in ffi mode");
            process::exit(2);
        });
        match ffi_main::run_ffi(ffi_main::FfiOptions {
            entry,
            ffi: opts.ffi.clone(),
            lib: opts.lib.clone(),
            import_map: opts.import_map.clone(),
            ticks: opts.ticks,
        }) {
            Ok(()) => return,
            Err(e) => {
                eprintln!("blitz-boa-runner: {e}");
                process::exit(1);
            }
        }
    }
    match run(opts) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("blitz-boa-runner: {e}");
            process::exit(1);
        }
    }
}

/// Find the `<body>` element under a document/root node.
fn find_body(inner: &BaseDocument, id: NodeId) -> Option<NodeId> {
    let node = inner.get_node(id)?;
    if node
        .data
        .downcast_element()
        .map(|e| &*e.name.local == "body")
        .unwrap_or(false)
    {
        return Some(id);
    }
    for child in node.children.iter() {
        if let Some(found) = find_body(inner, *child) {
            return Some(found);
        }
    }
    None
}

fn run(opts: Options) -> Result<(), String> {
    let html_path = opts
        .html
        .canonicalize()
        .map_err(|e| format!("{}: {e}", opts.html.display()))?;
    let html = fs::read_to_string(&html_path)
        .map_err(|e| format!("read {}: {e}", html_path.display()))?;
    let base_url = Url::from_file_path(&html_path)
        .map_err(|_| format!("invalid file URL for {}", html_path.display()))?;

    let mut doc = ScriptDocument::from_html(
        &html,
        DocumentConfig {
            base_url: Some(base_url.to_string()),
            html_parser_provider: Some(Arc::new(HtmlProvider)),
            ..Default::default()
        },
    )
    .without_timer_thread()
    .with_virtual_time();

    let wall_start = Instant::now();
    if opts.shim {
        doc.eval(WEB_COMPAT_SHIM);
    }
    doc.execute_scripts();
    let mut errors = doc.take_js_errors();
    let mut ticks = 1usize;

    let virtual_deadline = doc.clock_now() + opts.budget;
    while ticks < opts.max_ticks && wall_start.elapsed() < opts.budget {
        doc.poll(None);
        doc.inner_mut().resolve_at_time_origin();
        errors.extend(doc.take_js_errors());

        let Some(deadline) = doc.next_deadline() else {
            break;
        };
        if deadline > virtual_deadline {
            break;
        }
        if deadline <= doc.clock_now() {
            // Timers that are due but still pending: nudge virtual time forward
            // so the next poll sees them as expired.
            doc.advance_clock_to(doc.clock_now() + Duration::from_millis(1));
        } else {
            doc.advance_clock_to(deadline);
        }
        ticks += 1;
    }
    // Final layout pass so the reported DOM reflects the last tick.
    doc.inner_mut().resolve_at_time_origin();
    errors.extend(doc.take_js_errors());
    let messages = doc.take_messages();

    let inner = doc.inner();
    let node_count = inner.query_selector_all("*").map(|v| v.len()).unwrap_or(0);
    let root = inner.root_node().id;
    // Document.text_content() is empty by DOM spec; report the <body> subtree.
    let body_text = find_body(&inner, root)
        .and_then(|id| inner.get_node(id))
        .map(|n| n.text_content())
        .unwrap_or_default();
    let body_text_len = body_text.chars().count();
    let preview: String = body_text.chars().take(600).collect();
    let elapsed_ms = wall_start.elapsed().as_millis();

    println!(
        "[boa] entry={} nodes={} text_chars={} ticks={} errors={} messages={} elapsed_ms={}",
        html_path.display(),
        node_count,
        body_text_len,
        ticks,
        errors.len(),
        messages.len(),
        elapsed_ms
    );
    if opts.dump_dom {
        let inner = doc.inner();
        let root_id = inner.root_node().id;
        let mut html = String::new();
        if let Some(root_node) = inner.get_node(root_id) {
            // Prefer serializing <body>; the <head> dump is mostly <style> noise.
            let body = find_body(&inner, root_id).and_then(|id| inner.get_node(id));
            match body {
                Some(body) => body.write_outer_html_pretty(&mut html),
                None => {
                    for child in root_node.children.iter() {
                        if let Some(n) = inner.get_node(*child) {
                            n.write_outer_html_pretty(&mut html);
                        }
                    }
                }
            }
        }
        let mut preview_html: String = html.chars().take(6000).collect();
        if html.chars().count() > 6000 {
            preview_html.push_str("\n<!-- ...truncated... -->");
        }
        println!("--- DOM html ---");
        println!("{preview_html}");
        println!("--- end DOM html ---");
        println!("--- DOM text preview ---");
        println!("{preview}");
        println!("--- end preview ---");
    }
    for (i, err) in errors.iter().take(opts.dump_errors).enumerate() {
        let one_line = err.replace('\n', " ");
        println!("[boa:error {}] {}", i + 1, one_line);
    }
    if errors.len() > opts.dump_errors {
        println!("[boa] ... {} more errors", errors.len() - opts.dump_errors);
    }

    if let Some(json_path) = opts.json {
        let report = serde_json::json!({
            "backend": "boa",
            "entry": html_path.to_string_lossy(),
            "nodes": node_count,
            "text_chars": body_text_len,
            "ticks": ticks,
            "elapsed_ms": elapsed_ms,
            "messages": messages,
            "error_count": errors.len(),
            "errors": errors,
            "dom_text_preview": preview,
        });
        if let Some(parent) = json_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        fs::write(&json_path, serde_json::to_string_pretty(&report).unwrap())
            .map_err(|e| format!("write {}: {e}", json_path.display()))?;
        println!("[boa] report: {}", json_path.display());
    }

    Ok(())
}
