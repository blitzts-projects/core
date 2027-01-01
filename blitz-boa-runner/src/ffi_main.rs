//! FFI backend execution: same `ffi.json` + `libblitz_capi` as scriptc,
//! with Boa as the JS engine instead of AOT compilation.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use boa_engine::builtins::promise::PromiseState;
use boa_engine::module::{
    Module, ModuleLoader, ModuleRequest, Referrer, SimpleModuleLoader,
};
use boa_engine::{Context, JsError, JsResult, JsString, JsValue, Source};
use boa_runtime::extensions::{
    Base64Extension, ConsoleExtension, EncodingExtension, MicrotaskExtension, RuntimeExtension,
};

use crate::ffi::{default_paths, register_ffi};

/// Resolves bare package specifiers (`@blitzts/dom`, etc.) through an import
/// map while delegating caching and relative-path resolution to Boa's
/// `SimpleModuleLoader`.
struct MappingLoader {
    inner: Rc<SimpleModuleLoader>,
    /// (exact specifier or prefix ending in "/", target path)
    map: Vec<(String, String)>,
}

impl ModuleLoader for MappingLoader {
    async fn load_imported_module(
        self: Rc<Self>,
        referrer: Referrer,
        request: ModuleRequest,
        context: &RefCell<&mut Context>,
    ) -> JsResult<Module> {
        let spec = request.specifier().to_std_string_escaped();
        let mapped = self.map.iter().find_map(|(key, target)| {
            if let Some(prefix) = key.strip_suffix('/') {
                spec.strip_prefix(prefix)
                    .map(|rest| format!("{target}{rest}"))
            } else if spec == *key {
                Some(target.clone())
            } else {
                None
            }
        });
        let request = match mapped {
            Some(target) => ModuleRequest::from_specifier(JsString::from(target)),
            None => request,
        };
        self.inner
            .clone()
            .load_imported_module(referrer, request, context)
            .await
    }
}

fn load_import_map(path: &Path) -> Result<Vec<(String, String)>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let raw: HashMap<String, String> =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    let mut entries: Vec<(String, String)> = raw
        .into_iter()
        .map(|(key, value)| {
            let target = if Path::new(&value).is_absolute() {
                value
            } else {
                base.join(&value).to_string_lossy().into_owned()
            };
            (key, target)
        })
        .collect();
    // Longest prefixes first so more specific mappings win.
    entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    Ok(entries)
}

pub struct FfiOptions {
    pub entry: PathBuf,
    pub ffi: Option<PathBuf>,
    pub lib: Option<PathBuf>,
    pub import_map: Option<PathBuf>,
    pub ticks: usize,
}

pub fn run_ffi(opts: FfiOptions) -> Result<(), String> {
    let entry = opts
        .entry
        .canonicalize()
        .map_err(|e| format!("{}: {e}", opts.entry.display()))?;
    let (default_ffi, default_lib) = default_paths();
    let ffi = opts.ffi.unwrap_or(default_ffi);
    let lib = opts.lib.unwrap_or(default_lib);

    // SimpleModuleLoader caches parsed modules by canonical path, which is
    // required for cyclic ES module graphs (the @blitzts/dom sources have many).
    let inner = Rc::new(
        SimpleModuleLoader::new(entry.parent().unwrap_or(Path::new(".")))
            .map_err(|e| format!("create module loader: {e}"))?,
    );
    let map = match &opts.import_map {
        Some(path) => load_import_map(path)?,
        None => Vec::new(),
    };
    let loader = Rc::new(MappingLoader { inner: inner.clone(), map });
    let mut context = Context::builder()
        .module_loader(loader)
        .build()
        .map_err(|e| format!("build Boa context: {e:?}"))?;
    ConsoleExtension::default()
        .register(None, &mut context)
        .map_err(|e| format!("register console: {e:?}"))?;
    EncodingExtension
        .register(None, &mut context)
        .map_err(|e| format!("register encoding: {e:?}"))?;
    MicrotaskExtension
        .register(None, &mut context)
        .map_err(|e| format!("register microtask: {e:?}"))?;
    Base64Extension
        .register(None, &mut context)
        .map_err(|e| format!("register base64: {e:?}"))?;
    let count = register_ffi(&mut context, &ffi, &lib)?;

    let start = Instant::now();
    let code = fs::read_to_string(&entry).map_err(|e| format!("read {}: {e}", entry.display()))?;
    let source = Source::from_reader(code.as_bytes(), Some(entry.as_path()));
    let module = Module::parse(source, None, &mut context)
        .map_err(|e| format!("parse {}: {:?}", entry.display(), e))?;
    inner.insert(entry.clone(), module.clone());
    let promise = module.load_link_evaluate(&mut context);
    let mut error = None;
    for _ in 0..opts.ticks {
        if let Err(e) = context.run_jobs() {
            error = Some(format!("{e:?}"));
            break;
        }
        if !matches!(promise.state(), PromiseState::Pending) {
            break;
        }
    }
    if let PromiseState::Rejected(reason) = promise.state() {
        error = Some(format_js_error(&reason, &mut context));
    }

    println!(
        "[boa-ffi] backend=boa ffi_functions={} entry={} ticks={} elapsed_ms={}",
        count,
        entry.display(),
        opts.ticks,
        start.elapsed().as_millis()
    );
    if let Some(e) = error {
        eprintln!("[boa-ffi] error: {e}");
        return Err(e);
    }
    Ok(())
}

fn format_js_error(value: &JsValue, context: &mut Context) -> String {
    if let Ok(text) = value.to_string(context) {
        let message = text.to_std_string_lossy();
        if let Ok(obj) = value.to_object(context) {
            if let Ok(stack) = obj.get(JsString::from("stack"), context) {
                if !stack.is_undefined() && !stack.is_null() {
                    if let Ok(s) = stack.to_string(context) {
                        return format!("{message}\n{}", s.to_std_string_lossy());
                    }
                }
            }
        }
        return message;
    }
    format!("{value:?}")
}
