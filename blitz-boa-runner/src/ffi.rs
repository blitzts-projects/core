//! Boa bindings generated at runtime from the same `ffi.json` manifest that
//! `scriptc build --ffi` consumes.
//!
//! Every `blitz_*` C ABI symbol in `libblitz_capi` is registered as a global JS
//! function with the exact TypeScript name and signature from `blitz.d.ts`.
//! That lets the Boa backend run the exact same `@blitzts/dom` / `@blitzts/react`
//! sources as the scriptc backend, with no second DOM implementation.

use std::cell::RefCell;
use std::ffi::c_void;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use boa_engine::object::FunctionObjectBuilder;
use boa_engine::object::builtins::{JsTypedArray, JsUint8Array};
use boa_engine::property::Attribute;
use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
};
use libffi::middle::{Arg, Cif, CodePtr, Type};
use libffi::raw::ffi_cif;
use libloading::Library;
use serde::Deserialize;

#[derive(Deserialize)]
struct Manifest {
    #[allow(dead_code)]
    ffi_format: u32,
    functions: Vec<FnSpec>,
    #[serde(default)]
    libraries: Vec<String>,
}

#[derive(Deserialize)]
struct FnSpec {
    name: String,
    symbol: String,
    #[serde(default)]
    params: Vec<Param>,
    returns: String,
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Param {
    Callback { callback: CallbackSpec },
    Context { context: String },
    Simple(String),
}

#[derive(Clone, Deserialize)]
struct CallbackSpec {
    #[allow(dead_code)]
    id: String,
    params: Vec<Param>,
    returns: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CType {
    Void,
    U8,
    U32,
    I32,
    F32,
    F64,
    Ptr,
    Usize,
}

impl CType {
    fn from_abi(name: &str) -> Self {
        match name {
            "void" => Self::Void,
            "bool" => Self::U8,
            "u32" => Self::U32,
            "i32" => Self::I32,
            "f32" => Self::F32,
            "f64" => Self::F64,
            "string" | "bytes" | "mutable-bytes" => Self::Ptr,
            "callback" | "context" => Self::Ptr,
            _ => Self::Usize,
        }
    }

    fn ffi_type(self) -> Type {
        match self {
            Self::Void => Type::void(),
            Self::U8 => Type::u8(),
            Self::U32 => Type::u32(),
            Self::I32 => Type::i32(),
            Self::F32 => Type::f32(),
            Self::F64 => Type::f64(),
            Self::Ptr => Type::pointer(),
            Self::Usize => Type::usize(),
        }
    }
}

/// Expand a manifest param into the raw C argument slots.
/// `string` / `bytes` / `mutable-bytes` each expand to `(ptr, len)`.
/// `callback` / `context` each expand to one `void *`.
fn expand_param(param: &Param) -> Vec<CType> {
    match param {
        Param::Simple(name) => match name.as_str() {
            "string" | "bytes" | "mutable-bytes" => vec![CType::Ptr, CType::Usize],
            other => vec![CType::from_abi(other)],
        },
        Param::Callback { .. } | Param::Context { .. } => vec![CType::Ptr],
    }
}

/// JS-visible parameters of a callback (excluding trailing `void *ctx`).
fn callback_js_params(spec: &CallbackSpec) -> Vec<Param> {
    spec.params
        .iter()
        .filter(|p| !matches!(p, Param::Context { .. }))
        .cloned()
        .collect()
}

/// C types of a callback trampoline (including the trailing `void *ctx`).
fn callback_c_types(spec: &CallbackSpec) -> Vec<CType> {
    let mut types: Vec<CType> = callback_js_params(spec)
        .iter()
        .flat_map(expand_param)
        .collect();
    types.push(CType::Ptr);
    types
}

fn js_param_count(params: &[Param]) -> usize {
    params
        .iter()
        .filter(|p| !matches!(p, Param::Context { .. }))
        .count()
}

struct CallbackState {
    params: Vec<Param>,
    /// Index in `ACTIVE.callbacks`, kept alive for GC.
    callback_index: usize,
}

thread_local! {
    static ACTIVE: RefCell<Active> = RefCell::new(Active {
        context: std::ptr::null_mut(),
        callbacks: Vec::new(),
        closures: Vec::new(),
    });
}

struct Active {
    context: *mut Context,
    callbacks: Vec<JsObject>,
    /// Retained C callback trampolines; must outlive every `blitzSet*Callback` registration.
    closures: Vec<libffi::middle::Closure<'static>>,
}

fn js_string_from_c(ptr: *const u8, len: usize) -> JsValue {
    if ptr.is_null() || len == 0 {
        return JsValue::from(JsString::from(""));
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    JsValue::from(JsString::from(String::from_utf8_lossy(bytes).into_owned()))
}

fn js_bytes_from_c(ptr: *const u8, len: usize, context: &mut Context) -> JsValue {
    if ptr.is_null() || len == 0 {
        return JsUint8Array::from_iter([], context)
            .map(JsValue::from)
            .unwrap_or_else(|_| JsValue::undefined());
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    JsUint8Array::from_iter(bytes.iter().copied(), context)
        .map(JsValue::from)
        .unwrap_or_else(|_| JsValue::undefined())
}

/// Decode one JS-visible param from consecutive C argument slots.
/// `args` is libffi's `void **args`: each slot points to the raw C argument
/// value, so scalar reads must dereference `args[slot]` once.
fn decode_param(
    param: &Param,
    args: *const *const c_void,
    slot: &mut usize,
    context: &mut Context,
) -> JsValue {
    unsafe {
        let read = |slot: usize| *args.add(slot);
        match param {
            Param::Simple(name) => match name.as_str() {
                "u32" => {
                    let v = *(read(*slot) as *const u32);
                    *slot += 1;
                    JsValue::from(v)
                }
                "i32" => {
                    let v = *(read(*slot) as *const i32);
                    *slot += 1;
                    JsValue::from(v)
                }
                "f32" => {
                    let v = *(read(*slot) as *const f32);
                    *slot += 1;
                    JsValue::from(v)
                }
                "f64" => {
                    let v = *(read(*slot) as *const f64);
                    *slot += 1;
                    JsValue::from(v)
                }
                "bool" => {
                    let v = *(read(*slot) as *const u8);
                    *slot += 1;
                    JsValue::from(v != 0)
                }
                "string" | "bytes" | "mutable-bytes" => {
                    let p = *(read(*slot) as *const *const u8);
                    let len = *(read(*slot + 1) as *const usize);
                    *slot += 2;
                    if name == "string" {
                        js_string_from_c(p, len)
                    } else {
                        js_bytes_from_c(p, len, context)
                    }
                }
                other => {
                    *slot += expand_param(param).len();
                    let _ = other;
                    JsValue::undefined()
                }
            },
            // Callback parameters inside callbacks are not used by the current ABI.
            Param::Callback { .. } | Param::Context { .. } => {
                *slot += expand_param(param).len();
                JsValue::undefined()
            }
        }
    }
}

unsafe extern "C" fn dispatch_void(
    _cif: &ffi_cif,
    _result: &mut (),
    args: *const *const c_void,
    state: &CallbackState,
) {
    unsafe { invoke_js(state, args) };
}

unsafe extern "C" fn dispatch_u32(
    _cif: &ffi_cif,
    result: &mut u32,
    args: *const *const c_void,
    state: &CallbackState,
) {
    *result = unsafe { invoke_js(state, args) };
}

/// Decode raw C argument slots according to the callback's JS signature and
/// invoke the retained JS function.
fn invoke_js(state: &CallbackState, args: *const *const c_void) -> u32 {
    // Never hold the ACTIVE borrow across JS execution: a JS callback may call
    // back into another `blitz_*` FFI function (and re-enter ACTIVE).
    let (ctx_ptr, callback) = ACTIVE.with(|active| {
        let a = active.borrow();
        (a.context, a.callbacks.get(state.callback_index).cloned())
    });
    let Some(callback) = callback else {
        return 0;
    };
    let ctx = unsafe { &mut *(ctx_ptr as *mut Context) };
    let mut slot = 0usize;
    let mut js_args = Vec::with_capacity(state.params.len());
    for param in &state.params {
        js_args.push(decode_param(param, args, &mut slot, ctx));
    }
    match callback.call(&JsValue::undefined(), &js_args, ctx) {
        Ok(v) => v.to_number(ctx).unwrap_or(0.0) as u32,
        Err(e) => {
            // Report callback exceptions without unwinding across the C ABI boundary.
            eprintln!("[boa-ffi] callback error: {}", e.to_string());
            0
        }
    }
}

struct FnCall {
    cif: Cif,
    code: CodePtr,
    params: Vec<Param>,
    returns: CType,
    nargs: usize,
    js_args: usize,
}

enum CVal {
    U8(u8),
    U32(u32),
    I32(i32),
    F32(f32),
    F64(f64),
    Ptr(*mut c_void),
    Usize(usize),
}

struct Converted {
    slots: Vec<CVal>,
    /// (owned buffer index, capacity) for `mutable-bytes` writeback.
    mutable: Option<(usize, usize)>,
    /// Stable `CallbackState` pointer, passed as the following `context` slot.
    state_ptr: Option<*mut c_void>,
}

fn js_to_c_arg(
    value: &JsValue,
    param: &Param,
    context: &mut Context,
    states: &mut Vec<&'static CallbackState>,
    owned: &mut Vec<Vec<u8>>,
) -> JsResult<Converted> {
    match param {
        Param::Simple(name) => match name.as_str() {
            "u32" => Ok(Converted {
                slots: vec![CVal::U32(value.to_number(context)? as u32)],
                mutable: None,
                state_ptr: None,
            }),
            "i32" => Ok(Converted {
                slots: vec![CVal::I32(value.to_number(context)? as i32)],
                mutable: None,
                state_ptr: None,
            }),
            "f32" => Ok(Converted {
                slots: vec![CVal::F32(value.to_number(context)? as f32)],
                mutable: None,
                state_ptr: None,
            }),
            "f64" => Ok(Converted {
                slots: vec![CVal::F64(value.to_number(context)?)],
                mutable: None,
                state_ptr: None,
            }),
            "bool" => Ok(Converted {
                slots: vec![CVal::U8(u8::from(value.to_boolean()))],
                mutable: None,
                state_ptr: None,
            }),
            "string" => {
                let s = value.to_string(context)?.to_std_string_lossy();
                let mut bytes = s.into_bytes();
                let ptr = bytes.as_mut_ptr() as *mut c_void;
                let len = bytes.len();
                owned.push(bytes);
                Ok(Converted {
                    slots: vec![CVal::Ptr(ptr), CVal::Usize(len)],
                    mutable: None,
                    state_ptr: None,
                })
            }
            "bytes" => {
                let arr = JsUint8Array::from_object(value.to_object(context)?).map_err(|_| {
                    JsError::from(JsNativeError::typ().with_message("expected Uint8Array for bytes"))
                })?;
                let mut bytes = arr.to_vec(context)?;
                let ptr = bytes.as_mut_ptr() as *mut c_void;
                let len = bytes.len();
                owned.push(bytes);
                Ok(Converted {
                    slots: vec![CVal::Ptr(ptr), CVal::Usize(len)],
                    mutable: None,
                    state_ptr: None,
                })
            }
            "mutable-bytes" => {
                let arr = JsUint8Array::from_object(value.to_object(context)?).map_err(|_| {
                    JsError::from(
                        JsNativeError::typ().with_message("expected Uint8Array for mutable-bytes"),
                    )
                })?;
                let len = arr.byte_length(context)?;
                let buf = vec![0u8; len];
                let ptr = buf.as_ptr() as *mut c_void;
                let owned_index = owned.len();
                owned.push(buf);
                Ok(Converted {
                    slots: vec![CVal::Ptr(ptr), CVal::Usize(len)],
                    mutable: Some((owned_index, len)),
                    state_ptr: None,
                })
            }
            other => Err(JsError::from(
                JsNativeError::typ().with_message(format!("unsupported ABI param type: {other}")),
            )),
        },
        Param::Callback { callback } => {
            let js_fn = value.as_object().ok_or_else(|| {
                JsError::from(JsNativeError::typ().with_message("expected callback function"))
            })?;
            let callback_index = ACTIVE.with(|active| {
                let mut a = active.borrow_mut();
                a.callbacks.push(js_fn.clone());
                a.callbacks.len() - 1
            });
            let params = callback_js_params(callback);
            let c_types = callback_c_types(callback);
            let result_type = CType::from_abi(&callback.returns);
            let state: &'static CallbackState = Box::leak(Box::new(CallbackState {
                params,
                callback_index,
            }));
            states.push(state);
            let state_ptr = state as *const CallbackState as *mut c_void;

            let cif = Cif::new(c_types.iter().copied().map(CType::ffi_type), result_type.ffi_type());
            let closure = match result_type {
                CType::Void => libffi::middle::Closure::new(cif, dispatch_void, state),
                _ => libffi::middle::Closure::new(cif, dispatch_u32, state),
            };
            let code = closure.code_ptr();
            let raw = *code as *const () as *mut c_void;
            ACTIVE.with(|active| active.borrow_mut().closures.push(closure));
            Ok(Converted {
                slots: vec![CVal::Ptr(raw)],
                mutable: None,
                state_ptr: Some(state_ptr),
            })
        }
        Param::Context { .. } => Err(JsError::from(
            JsNativeError::typ().with_message("context param must be synthesized by the runner"),
        )),
    }
}

fn call_ffi(call: &FnCall, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let mut vals: Vec<CVal> = Vec::with_capacity(call.nargs);
    let mut mut_bytes: Vec<(usize, usize, usize)> = Vec::new(); // (js_arg_index, len, owned_index)
    let mut states = Vec::new();
    let mut owned: Vec<Vec<u8>> = Vec::new();
    let mut last_state_ptr: *mut c_void = std::ptr::null_mut();
    let mut js_index = 0usize;

    for param in &call.params {
        if matches!(param, Param::Context { .. }) {
            vals.push(CVal::Ptr(last_state_ptr));
            continue;
        }
        let arg = args.get(js_index).ok_or_else(|| {
            JsError::from(JsNativeError::typ().with_message("missing FFI arguments"))
        })?;
        let converted = js_to_c_arg(arg, param, context, &mut states, &mut owned)?;
        if let Some(state_ptr) = converted.state_ptr {
            last_state_ptr = state_ptr;
        }
        if let Some((owned_index, len)) = converted.mutable {
            mut_bytes.push((js_index, len, owned_index));
        }
        vals.extend(converted.slots);
        js_index += 1;
    }

    debug_assert_eq!(vals.len(), call.nargs, "CIF argument count mismatch");

    let c_args: Vec<Arg> = vals
        .iter()
        .map(|v| match v {
            CVal::U8(x) => Arg::new(x),
            CVal::U32(x) => Arg::new(x),
            CVal::I32(x) => Arg::new(x),
            CVal::F32(x) => Arg::new(x),
            CVal::F64(x) => Arg::new(x),
            CVal::Ptr(x) => Arg::new(x),
            CVal::Usize(x) => Arg::new(x),
        })
        .collect();

    // SAFETY: `code` is a valid symbol from the loaded libblitz_capi, and the
    // CIF and argument slots were derived from the same ffi.json manifest.
    // Active context pointer is set for synchronous C -> JS callbacks.
    let prev = ACTIVE.with(|active| {
        let mut a = active.borrow_mut();
        let prev = a.context;
        a.context = context as *mut Context;
        prev
    });
    let result = unsafe {
        match call.returns {
            CType::Void => {
                call.cif.call::<()>(call.code, &c_args);
                JsValue::undefined()
            }
            CType::U8 => JsValue::from(call.cif.call::<u8>(call.code, &c_args)),
            CType::U32 => JsValue::from(call.cif.call::<u32>(call.code, &c_args)),
            CType::I32 => JsValue::from(call.cif.call::<i32>(call.code, &c_args)),
            CType::F32 => JsValue::from(call.cif.call::<f32>(call.code, &c_args)),
            CType::F64 => JsValue::from(call.cif.call::<f64>(call.code, &c_args)),
            _ => {
                call.cif.call::<()>(call.code, &c_args);
                JsValue::undefined()
            }
        }
    };
    ACTIVE.with(|active| active.borrow_mut().context = prev);

    // Copy C-written buffers back into the caller's Uint8Array objects.
    // Numeric returns encode the number of bytes written; bool/void do not.
    let written_len = match call.returns {
        CType::I32 | CType::U32 => {
            let n = result.to_number(context).unwrap_or(-1.0);
            if n > 0.0 { Some(n as usize) } else { None }
        }
        _ => None,
    };
    for (js_index, len, owned_index) in mut_bytes {
        let written = written_len.map(|n| n.min(len)).unwrap_or(len);
        let slice = &owned[owned_index][..written];
        let arr = JsUint8Array::from_object(args[js_index].to_object(context)?)?;
        let src = JsUint8Array::from_iter(slice.iter().copied(), context)?;
        let _ = arr.set_values(src.into(), Some(0), context);
    }

    Ok(result)
}

/// Load `libblitz_capi` from `lib_path` and register every manifest function
/// as a global JS function on `context`.
pub fn register_ffi(context: &mut Context, ffi_path: &Path, lib_path: &Path) -> Result<usize, String> {
    let manifest_text = fs::read_to_string(ffi_path)
        .map_err(|e| format!("read {}: {e}", ffi_path.display()))?;
    let manifest: Manifest = serde_json::from_str(&manifest_text)
        .map_err(|e| format!("parse {}: {e}", ffi_path.display()))?;
    // SAFETY: libblitz_capi is a trusted native library built from this workspace.
    let lib = unsafe { Library::new(lib_path) }
        .map_err(|e| format!("load {}: {e}", lib_path.display()))?;

    let mut count = 0usize;
    for spec in manifest.functions {
        let symbol: libloading::Symbol<*const c_void> = unsafe { lib.get(spec.symbol.as_bytes()) }
            .map_err(|e| format!("resolve symbol {}: {e}", spec.symbol))?;
        let code = CodePtr(*symbol as *mut c_void);
        let c_types: Vec<CType> = spec.params.iter().flat_map(expand_param).collect();
        let returns = CType::from_abi(&spec.returns);
        let call = Rc::new(FnCall {
            cif: Cif::new(c_types.iter().copied().map(CType::ffi_type), returns.ffi_type()),
            code,
            nargs: c_types.len(),
            js_args: js_param_count(&spec.params),
            params: spec.params.clone(),
            returns,
        });
        let function = unsafe {
            let call = Rc::clone(&call);
            NativeFunction::from_closure(move |_this, args, ctx| {
                call_ffi(&call, args, ctx)
            })
        };
        let obj = FunctionObjectBuilder::new(context.realm(), function)
            .name(JsString::from(spec.name.clone()))
            .length(call.js_args)
            .build();
        context
            .register_global_property(JsString::from(spec.name.clone()), obj, Attribute::all())
            .map_err(|e| format!("register {}: {e}", spec.name))?;
        count += 1;
    }

    // Keep the dynamic library loaded for the lifetime of the process.
    std::mem::forget(lib);
    Ok(count)
}

/// Resolve default `ffi.json` and `libblitz_capi.so` paths relative to the runner.
pub fn default_paths() -> (std::path::PathBuf, std::path::PathBuf) {
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let workspace = exe
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let ffi = workspace.join("blitz-capi/examples/scriptc-app/ffi.json");
    let lib = workspace.join("target/release/libblitz_capi.so");
    (ffi, lib)
}
