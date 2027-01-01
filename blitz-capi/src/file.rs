//! Native file-picker bridge for `<input type="file">`.
//!
//! Blitz's `ShellProvider::open_file_dialog` is implemented here with `rfd`,
//! so a scriptc-driven document can open the OS file chooser without pulling
//! in a full windowing shell. A thread-local override plus virtual file bytes
//! allow headless hosts and CI to drive the exact same selection path.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use blitz_dom::{LocalName, QualName, local_name, ns};
use blitz_traits::shell::{FileDialogFilter, ShellProvider};

use crate::c_fn;
use crate::events::QueuedEvent;
use crate::state::{ERR_NOT_FOUND, Handle, State, in_str, out_slice, with_state, write_bytes};

thread_local! {
    /// When set, `open_file_dialog` returns these paths instead of showing a
    /// native dialog. An empty vector simulates a cancelled dialog.
    static FILE_DIALOG_OVERRIDE: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    /// In-memory file contents keyed by path (used by virtual selections).
    pub(crate) static VIRTUAL_FILES: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
}

/// Locate the document and `NodeId` owning a globally unique node handle.
pub(crate) fn find_node(
    state: &State,
    handle: Handle,
) -> Option<(Handle, Handle, blitz_dom::NodeId)> {
    for (&doc_handle, ds) in state.engines.values().flat_map(|e| e.docs.iter()) {
        if let Some(id) = ds.nodes.node_id(handle) {
            return Some((doc_handle, ds.engine, id));
        }
    }
    None
}

/// Shell provider used by every document created through the C ABI.
pub(crate) struct FileDialogShellProvider;

impl ShellProvider for FileDialogShellProvider {
    fn open_file_dialog(
        &self,
        multiple: bool,
        filter: Option<FileDialogFilter>,
    ) -> Vec<PathBuf> {
        let override_paths = FILE_DIALOG_OVERRIDE.with(|cell| cell.borrow().clone());
        if let Some(paths) = override_paths {
            return paths.into_iter().map(PathBuf::from).collect();
        }
        let mut dialog = rfd::FileDialog::new();
        if let Some(FileDialogFilter { name, extensions }) = filter {
            dialog = dialog.add_filter(&name, &extensions);
        }
        let files = if multiple {
            dialog.pick_files()
        } else {
            dialog.pick_file().map(|file| vec![file])
        };
        files.unwrap_or_default()
    }
}

pub(crate) fn dialog_provider() -> Arc<dyn ShellProvider> {
    Arc::new(FileDialogShellProvider)
}

/// Translate an HTML `accept` attribute into an `rfd` filter.
fn accept_filter(accept: &str) -> Option<FileDialogFilter> {
    let mut extensions: Vec<String> = Vec::new();
    for token in accept.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some(ext) = token.strip_prefix('.') {
            let ext = ext.trim().to_ascii_lowercase();
            if !ext.is_empty() && !extensions.contains(&ext) {
                extensions.push(ext);
            }
            continue;
        }
        let known: &[&str] = match token.to_ascii_lowercase().as_str() {
            "image/*" => &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico"],
            "audio/*" => &["mp3", "wav", "ogg", "flac", "m4a", "aac"],
            "video/*" => &["mp4", "webm", "mov", "avi", "mkv"],
            "text/*" => &["txt", "md", "csv", "html", "css", "js", "ts", "json", "xml"],
            "application/pdf" | ".pdf" => &["pdf"],
            "application/json" => &["json"],
            "application/zip" => &["zip"],
            _ => &[],
        };
        for &ext in known {
            let ext = ext.to_string();
            if !extensions.contains(&ext) {
                extensions.push(ext);
            }
        }
    }
    if extensions.is_empty() {
        None
    } else {
        Some(FileDialogFilter {
            name: "Accepted files".to_string(),
            extensions,
        })
    }
}

fn file_data_of(state: &State, handle: Handle) -> Option<Vec<PathBuf>> {
    let (doc_handle, _, id) = find_node(state, handle)?;
    let ds = state
        .engines
        .values()
        .flat_map(|e| e.docs.iter())
        .find(|(_, ds)| ds.nodes.node_id(handle).is_some())
        .map(|(_, ds)| ds)?;
    let node = ds.doc.get_node(id)?;
    let el = node.data.downcast_element()?;
    if el.name.local != local_name!("input") || el.attr(local_name!("type")) != Some("file") {
        return None;
    }
    state.selected_files.get(&(doc_handle, handle)).cloned()
}

/// Store selected paths on an `<input type="file">` and mirror the first path
/// into the `value` attribute, matching browser behaviour.
pub(crate) fn apply_selected_files(doc_handle: Handle, node: Handle, paths: Vec<PathBuf>) -> u32 {
    let count = paths.len() as u32;
    let value = paths.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let first_name = paths.first()
        .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
        .unwrap_or_default();
    with_state(|s| {
        let Some((_, engine, id)) = find_node(s, node) else { return };
        s.selected_files.insert((doc_handle, node), paths);
        let Some(ds) = s.engines.get_mut(&engine).and_then(|e| e.docs.get_mut(&doc_handle)) else {
            return;
        };
        let mut mutr = ds.doc.mutate();
        if value.is_empty() {
            mutr.clear_attribute(id, QualName::new(None, ns!(), LocalName::from("value")));
        } else {
            mutr.set_attribute(id, QualName::new(None, ns!(), LocalName::from("value")), &value);
        }
    });
    crate::form::update_file_input_label(node, count as usize, &first_name);
    count
}

/// Default action for a non-cancelled `click` on `<input type="file">`.
/// Opens the file chooser and returns a `change` event to enqueue on the engine.
pub(crate) fn file_input_change_event(event: &QueuedEvent) -> Option<QueuedEvent> {
    let (doc_handle, _, _) = with_state(|s| find_node(s, event.target))?;
    if doc_handle != event.doc {
        return None;
    }
    // A click may land on the UA `<button>` / `<label>` subtree; walk the chain
    // up to the owning `<input type="file">`.
    let (input_handle, multiple, accept) = with_state(|s| {
        let ds = s.engines.values().flat_map(|e| e.docs.iter())
            .find(|(h, _)| **h == doc_handle)
            .map(|(_, ds)| ds)?;
        for &handle in &event.chain {
            let Some(id) = ds.nodes.node_id(handle) else { continue };
            let Some(node) = ds.doc.get_node(id) else { continue };
            let Some(el) = node.data.downcast_element() else { continue };
            if el.name.local == local_name!("input") && el.attr(local_name!("type")) == Some("file") {
                return Some((
                    handle,
                    el.attr(local_name!("multiple")).is_some(),
                    el.attr(local_name!("accept")).unwrap_or("").to_string(),
                ));
            }
        }
        None
    })?;
    let paths = dialog_provider().open_file_dialog(multiple, accept_filter(&accept));
    apply_selected_files(doc_handle, input_handle, paths);
    Some(QueuedEvent {
        name: "change".to_string(),
        target: input_handle,
        bubbles: true,
        ..event.clone()
    })
}

c_fn! {
    /// Override file dialog results with a JSON array of paths; empty string restores native dialog.
    blitz_set_file_dialog_result(json_ptr: *const u8, json_len: usize) -> () {
        let Some(json) = (unsafe { in_str(json_ptr, json_len) }) else { return };
        if json.is_empty() {
            FILE_DIALOG_OVERRIDE.with(|cell| *cell.borrow_mut() = None);
            return;
        }
        let paths: Vec<String> = serde_json::from_str(json).unwrap_or_default();
        FILE_DIALOG_OVERRIDE.with(|cell| *cell.borrow_mut() = Some(paths));
    }
}

c_fn! {
    /// Register in-memory bytes for a virtual selected file path.
    blitz_register_virtual_file(path_ptr: *const u8, path_len: usize, data_ptr: *mut u8, data_len: usize) -> () {
        let Some(path) = (unsafe { in_str(path_ptr, path_len) }) else { return };
        let bytes = unsafe { out_slice(data_ptr, data_len) }.to_vec();
        VIRTUAL_FILES.with(|cell| {
            cell.borrow_mut().insert(path.to_string(), bytes);
        });
    }
}

c_fn! {
    /// Open the native file picker for a file input node; returns the number of chosen files.
    blitz_node_open_file_dialog(
        node: Handle,
        multiple: u32,
        accept_ptr: *const u8,
        accept_len: usize,
    ) -> u32 {
        let Some(accept) = (unsafe { in_str(accept_ptr, accept_len) }) else { return 0 };
        let Some((doc_handle, _, _)) = with_state(|s| find_node(s, node)) else { return 0 };
        let provider = dialog_provider();
        let paths = provider.open_file_dialog(multiple != 0, accept_filter(accept));
        apply_selected_files(doc_handle, node, paths)
    }
}

c_fn! {
    /// Return the number of files selected on a file input node.
    blitz_node_get_file_count(node: Handle) -> u32 {
        with_state(|s| file_data_of(s, node).map(|files| files.len() as u32).unwrap_or(0))
    }
}

c_fn! {
    /// Write the UTF-8 path of selected file `index` into `out`; returns byte count or negative error.
    blitz_node_get_file_path(node: Handle, index: u32, out: *mut u8, cap: usize) -> i32 {
        let Some(path) = with_state(|s| {
            file_data_of(s, node).and_then(|files| files.get(index as usize).cloned())
        }) else {
            return ERR_NOT_FOUND;
        };
        let text = path.to_string_lossy();
        write_bytes(text.as_bytes(), out, cap)
    }
}

c_fn! {
    /// Write metadata (size f64, last-modified ms f64) of selected file `index` into `out`.
    blitz_node_get_file_meta(node: Handle, index: u32, out: *mut u8, cap: usize) -> bool {
        let Some(path) = with_state(|s| {
            file_data_of(s, node).and_then(|files| files.get(index as usize).cloned())
        }) else {
            return false;
        };
        let virtual_bytes = VIRTUAL_FILES.with(|cell| cell.borrow().get(&path.to_string_lossy().to_string()).cloned());
        let (size, modified_ms) = match virtual_bytes {
            Some(bytes) => (bytes.len() as f64, 0.0),
            None => match fs::metadata(&path) {
                Ok(meta) => {
                    let modified = meta.modified().ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs_f64() * 1000.0)
                        .unwrap_or(0.0);
                    (meta.len() as f64, modified)
                }
                Err(_) => (0.0, 0.0),
            },
        };
        if cap < 16 || out.is_null() {
            return false;
        }
        let bytes = unsafe { out_slice(out, 16) };
        bytes[0..8].copy_from_slice(&size.to_ne_bytes());
        bytes[8..16].copy_from_slice(&modified_ms.to_ne_bytes());
        true
    }
}

c_fn! {
    /// Read the bytes of selected file `index` into `out`; returns byte count or negative error.
    blitz_node_read_file(node: Handle, index: u32, out: *mut u8, cap: usize) -> i32 {
        let Some(path) = with_state(|s| {
            file_data_of(s, node).and_then(|files| files.get(index as usize).cloned())
        }) else {
            return ERR_NOT_FOUND;
        };
        let key = path.to_string_lossy().to_string();
        let virtual_bytes = VIRTUAL_FILES.with(|cell| cell.borrow().get(&key).cloned());
        let bytes = match virtual_bytes {
            Some(data) => data,
            None => match fs::read(&path) {
                Ok(data) => data,
                Err(_) => return ERR_NOT_FOUND,
            },
        };
        write_bytes(&bytes, out, cap)
    }
}

c_fn! {
    /// Clear the selected files on a file input node.
    blitz_node_clear_files(node: Handle) -> () {
        let Some((doc_handle, _, _)) = with_state(|s| find_node(s, node)) else { return };
        apply_selected_files(doc_handle, node, Vec::new());
    }
}
