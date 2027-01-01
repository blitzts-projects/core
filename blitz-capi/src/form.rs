//! Form submission, reset, and the user-agent subtree of `<input type="file">`.
//!
//! Blitz's `file-input` feature is intentionally disabled: its click handler
//! opens the dialog inside `handle_click` (before scriptc listeners can call
//! `preventDefault`) and its entry-list construction is private. This module
//! implements both pieces in the C ABI layer so the whole path — native button,
//! selection, `change`, `submit`/`reset`, and multipart upload — is controlled
//! from one place without patching upstream Blitz.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use blitz_dom::traversal::TreeTraverser;
use blitz_dom::{LocalName, QualName, local_name, ns};

use crate::c_fn;
use crate::events::QueuedEvent;
use crate::file::{VIRTUAL_FILES, apply_selected_files, find_node};
use crate::state::{ERR_NOT_FOUND, Handle, with_state, write_bytes};

const EMPTY_FILE_INPUT_LABEL: &str = "No File Selected";

/// Ensure `<input type="file">` owns the same UA button/label subtree Blitz
/// creates when its `file-input` feature is enabled. All created nodes are
/// registered in the document's `NodeMap` so event chains include them.
pub(crate) fn ensure_file_input_ua(node_handle: Handle) {
    with_state(|s| {
        let Some((doc_handle, engine, id)) = find_node(s, node_handle) else { return };
        let Some(ds) = s.engines.get_mut(&engine).and_then(|e| e.docs.get_mut(&doc_handle)) else {
            return;
        };
        let is_file_input = ds.doc.get_node(id).is_some_and(|n| {
            n.data.downcast_element().is_some_and(|el| {
                el.name.local == local_name!("input") && el.attr(local_name!("type")) == Some("file")
            })
        });
        if !is_file_input {
            return;
        }
        let mut mutr = ds.doc.mutate();
        if mutr.child_ids(id).len() >= 2 {
            return;
        }
        let button_id = mutr.create_element(
            QualName::new(None, ns!(html), LocalName::from("button")),
            vec![
                blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), LocalName::from("type")),
                    value: "button".to_string(),
                },
                blitz_dom::Attribute {
                    name: QualName::new(None, ns!(), LocalName::from("tabindex")),
                    value: "-1".to_string(),
                },
            ],
        );
        let label_id = mutr.create_element(
            QualName::new(None, ns!(html), LocalName::from("label")),
            Vec::new(),
        );
        let text_id = mutr.create_text_node(EMPTY_FILE_INPUT_LABEL);
        let button_text_id = mutr.create_text_node("Browse");
        mutr.append_children(id, &[button_id, label_id]);
        mutr.append_children(label_id, &[text_id]);
        mutr.append_children(button_id, &[button_text_id]);
        mutr.flush();
        drop(mutr);
        // Register the UA subtree so `node_chain` and hit-testing map every node.
        ds.handle(button_id);
        ds.handle(label_id);
        ds.handle(text_id);
        ds.handle(button_text_id);
    });
}

/// Update the UA label text to match the selected file list.
pub(crate) fn update_file_input_label(node_handle: Handle, count: usize, first_name: &str) {
    let label = match count {
        0 => EMPTY_FILE_INPUT_LABEL.to_string(),
        1 => first_name.to_string(),
        n => format!("{n} Files Selected"),
    };
    with_state(|s| {
        let Some((doc_handle, engine, id)) = find_node(s, node_handle) else { return };
        let Some(ds) = s.engines.get_mut(&engine).and_then(|e| e.docs.get_mut(&doc_handle)) else {
            return;
        };
        let text_id = {
            let mut mutr = ds.doc.mutate();
            let label_id = mutr.child_ids(id).get(1).copied();
            let text_id = label_id.and_then(|lid| mutr.child_ids(lid).first().copied());
            if let Some(text_id) = text_id {
                mutr.set_node_text(text_id, &label);
            }
            mutr.flush();
            text_id
        };
        if let Some(text_id) = text_id {
            ds.handle(text_id);
        }
    });
}

/// Ensure every `<input type="file">` in a freshly parsed document has its UA subtree.
pub(crate) fn ensure_document_file_inputs(doc_handle: Handle) {
    let handles = with_state(|s| {
        let Some((_, ds)) = s.engines.values_mut()
            .flat_map(|e| e.docs.iter_mut())
            .find(|(h, _)| **h == doc_handle)
        else { return Vec::new() };
        let ids: Vec<_> = TreeTraverser::new(&ds.doc).filter(|&id| {
            ds.doc.get_node(id).is_some_and(|n| {
                n.data.downcast_element().is_some_and(|el| {
                    el.name.local == local_name!("input") && el.attr(local_name!("type")) == Some("file")
                })
            })
        }).collect();
        ids.into_iter().map(|id| ds.handle(id)).collect()
    });
    for h in handles {
        ensure_file_input_ua(h);
    }
}

pub(crate) fn find_form_owner(doc: &blitz_dom::BaseDocument, node_id: blitz_dom::NodeId) -> Option<blitz_dom::NodeId> {
    let explicit = doc.get_node(node_id)?
        .data.downcast_element()?
        .attr(local_name!("form"));
    if let Some(id) = explicit {
        let target = doc.get_element_by_id(id)?;
        if doc.get_node(target).is_some_and(|n| {
            n.data.downcast_element().is_some_and(|el| el.name.local == local_name!("form"))
        }) {
            return Some(target);
        }
    }
    let mut current = doc.get_node(node_id)?.parent;
    while let Some(id) = current {
        let Some(node) = doc.get_node(id) else { break };
        if node.data.downcast_element().is_some_and(|el| el.name.local == local_name!("form")) {
            return Some(id);
        }
        current = node.parent;
    }
    None
}

fn has_datalist_ancestor(doc: &blitz_dom::BaseDocument, node_id: blitz_dom::NodeId) -> bool {
    let mut current = doc.get_node(node_id).and_then(|n| n.parent);
    while let Some(id) = current {
        let Some(node) = doc.get_node(id) else { break };
        if node.data.downcast_element().is_some_and(|el| el.name.local == local_name!("datalist")) {
            return true;
        }
        current = node.parent;
    }
    false
}

fn is_submitter(id: blitz_dom::NodeId, submitter: Option<blitz_dom::NodeId>) -> bool {
    Some(id) == submitter
}

pub(crate) fn is_submit_button(el: &blitz_dom::ElementData) -> bool {
    let tag = el.name.local.to_string();
    match tag.as_str() {
        "button" => matches!(el.attr(local_name!("type")), None | Some("submit")),
        "input" => matches!(el.attr(local_name!("type")), Some("submit" | "image")),
        _ => false,
    }
}

pub(crate) fn is_reset_button(el: &blitz_dom::ElementData) -> bool {
    let tag = el.name.local.to_string();
    match tag.as_str() {
        "button" | "input" => el.attr(local_name!("type")) == Some("reset"),
        _ => false,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FormEntry {
    pub name: String,
    pub value: FormValue,
}

#[derive(Clone, Debug)]
pub(crate) enum FormValue {
    Text(String),
    File { filename: String, content_type: String, bytes: Vec<u8> },
}

fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("txt" | "md" | "csv") => "text/plain",
        Some("html" | "htm") => "text/html",
        Some("css") => "text/css",
        Some("js" | "mjs" | "ts") => "text/javascript",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("mp3") => "audio/mpeg",
        Some("wav") => "audio/wav",
        Some("mp4") => "video/mp4",
        _ => "application/octet-stream",
    }
}

fn read_file_bytes(path: &Path) -> Vec<u8> {
    VIRTUAL_FILES.with(|cell| {
        cell.borrow()
            .get(&path.to_string_lossy().to_string())
            .cloned()
    }).unwrap_or_else(|| fs::read(path).unwrap_or_default())
}

/// Construct the form data set, including selected files from `State::selected_files`.
fn construct_entries(
    state: &crate::state::State,
    doc_handle: Handle,
    form_id: blitz_dom::NodeId,
    submitter: Option<blitz_dom::NodeId>,
) -> Vec<FormEntry> {
    let Some(ds) = state.engines.values().flat_map(|e| e.docs.iter())
        .find(|(h, _)| **h == doc_handle)
        .map(|(_, ds)| ds)
    else { return Vec::new() };
    let doc = &ds.doc;
    let mut entries = Vec::new();
    for control_id in TreeTraverser::new(doc) {
        let Some(node) = doc.get_node(control_id) else { continue };
        let Some(el) = node.data.downcast_element() else { continue };
        if find_form_owner(doc, control_id) != Some(form_id) {
            continue;
        }
        let element_type = el.attr(local_name!("type"));
        if has_datalist_ancestor(doc, control_id)
            || el.attr(local_name!("disabled")).is_some()
            || is_reset_button(el)
            || (el.name.local == local_name!("button") && !is_submitter(control_id, submitter))
            || (el.name.local == local_name!("input")
                && ((matches!(element_type, Some("checkbox" | "radio"))
                    && !el.checkbox_input_checked().unwrap_or(false))
                    || element_type == Some("button")
                    || (is_submit_button(el) && !is_submitter(control_id, submitter))))
            || element_type == Some("image")
        {
            continue;
        }
        let Some(name) = el.attr(local_name!("name")).filter(|s| !s.is_empty()) else { continue };
        let name = name.to_string();

        if el.name.local == local_name!("input") && element_type == Some("file") {
            let paths = ds.nodes.node_id_to_handle(control_id)
                .and_then(|h| state.selected_files.get(&(doc_handle, h)).cloned())
                .unwrap_or_default();
            if paths.is_empty() {
                entries.push(FormEntry {
                    name,
                    value: FormValue::File { filename: String::new(), content_type: "application/octet-stream".to_string(), bytes: Vec::new() },
                });
            } else {
                for path in paths {
                    let filename = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let content_type = mime_for_path(&path).to_string();
                    let bytes = read_file_bytes(&path);
                    entries.push(FormEntry {
                        name: name.clone(),
                        value: FormValue::File { filename, content_type, bytes },
                    });
                }
            }
            continue;
        }
        if el.name.local == local_name!("input")
            && element_type == Some("hidden")
            && name.eq_ignore_ascii_case("_charset_")
        {
            entries.push(FormEntry { name, value: FormValue::Text("UTF-8".to_string()) });
            continue;
        }
        if let Some(dirty) = ds.nodes.node_id_to_handle(control_id)
            .and_then(|h| state.dirty_values.get(&(doc_handle, h)).cloned())
        {
            entries.push(FormEntry { name, value: FormValue::Text(dirty) });
        } else if let Some(text) = el.text_input_data() {
            entries.push(FormEntry { name, value: FormValue::Text(text.editor.text().as_ref().to_string()) });
        } else if let Some(value) = el.attr(local_name!("value")) {
            entries.push(FormEntry { name, value: FormValue::Text(value.to_string()) });
        }
    }
    entries
}

fn submitter_attr(doc: &blitz_dom::BaseDocument, form: &blitz_dom::ElementData, submitter: Option<blitz_dom::NodeId>, attr: blitz_dom::LocalName) -> Option<String> {
    submitter
        .and_then(|id| doc.get_node(id))
        .and_then(|n| n.data.downcast_element())
        .and_then(|el| el.attr(attr.clone()).map(str::to_string))
        .or_else(|| form.attr(attr).map(str::to_string))
}

pub(crate) struct SerializedForm {
    pub method: String,
    pub url: String,
    pub content_type: String,
    pub body: Vec<u8>,
}

fn serialize_form(
    state: &crate::state::State,
    doc_handle: Handle,
    form_id: blitz_dom::NodeId,
    submitter: Option<blitz_dom::NodeId>,
) -> Option<SerializedForm> {
    let ds = state.engines.values().flat_map(|e| e.docs.iter())
        .find(|(h, _)| **h == doc_handle)
        .map(|(_, ds)| ds)?;
    let doc = &ds.doc;
    let node = doc.get_node(form_id)?;
    let form = node.data.downcast_element()?;
    let entries = construct_entries(state, doc_handle, form_id, submitter);
    let method = submitter_attr(doc, form, submitter, local_name!("formmethod"))
        .or_else(|| form.attr(local_name!("method")).map(str::to_string))
        .unwrap_or_else(|| "get".to_string())
        .to_ascii_uppercase();
    let action = submitter_attr(doc, form, submitter, local_name!("formaction"))
        .or_else(|| form.attr(local_name!("action")).map(str::to_string))
        .unwrap_or_default();
    let enctype = submitter_attr(doc, form, submitter, local_name!("formenctype"))
        .or_else(|| form.attr(local_name!("enctype")).map(str::to_string))
        .unwrap_or_else(|| "application/x-www-form-urlencoded".to_string())
        .to_ascii_lowercase();
    let base = ds.url.clone().unwrap_or_else(|| "http://localhost/".to_string());
    let mut parsed = reqwest::Url::parse(&base).ok()
        .and_then(|base| base.join(&action).ok())
        .unwrap_or_else(|| {
            reqwest::Url::parse(&format!("http://localhost/{}", action.trim_start_matches('/')))
                .unwrap_or_else(|_| reqwest::Url::parse("http://localhost/").unwrap())
        });
    let form_urlencoded = |entries: &[FormEntry]| -> String {
        let mut query = String::new();
        {
            let mut serializer = url::form_urlencoded::Serializer::new(&mut query);
            for entry in entries {
                let value = match &entry.value {
                    FormValue::Text(s) => s.clone(),
                    FormValue::File { filename, .. } => filename.clone(),
                };
                serializer.append_pair(&entry.name, &value);
            }
        }
        query
    };
    if method == "GET" {
        parsed.set_query(Some(&form_urlencoded(&entries)));
        return Some(SerializedForm {
            method,
            url: parsed.to_string(),
            content_type: String::new(),
            body: Vec::new(),
        });
    }
    let (content_type, body) = if enctype == "multipart/form-data" {
        static BOUNDARY_SEQ: AtomicU32 = AtomicU32::new(0);
        let boundary = format!(
            "----BlitzFormBoundary{}-{}",
            crate::state::now_ms() as u64,
            BOUNDARY_SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let mut body = Vec::new();
        for entry in &entries {
            body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            match &entry.value {
                FormValue::Text(text) => {
                    body.extend_from_slice(format!(
                        "Content-Disposition: form-data; name=\"{}\"\r\n\r\n",
                        entry.name.replace('"', "%22")
                    ).as_bytes());
                    body.extend_from_slice(text.as_bytes());
                }
                FormValue::File { filename, content_type, bytes } => {
                    body.extend_from_slice(format!(
                        "Content-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                        entry.name.replace('"', "%22"),
                        filename.replace('"', "%22"),
                        content_type
                    ).as_bytes());
                    body.extend_from_slice(bytes);
                }
            }
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        (format!("multipart/form-data; boundary={boundary}"), body)
    } else if enctype == "text/plain" {
        let mut text = String::new();
        for entry in &entries {
            let value = match &entry.value {
                FormValue::Text(s) => s.clone(),
                FormValue::File { filename, .. } => filename.clone(),
            };
            text.push_str(&entry.name);
            text.push('=');
            text.push_str(&value);
            text.push_str("\r\n");
        }
        ("text/plain".to_string(), text.into_bytes())
    } else {
        (enctype.clone(), form_urlencoded(&entries).into_bytes())
    };
    Some(SerializedForm { method, url: parsed.to_string(), content_type, body })
}

fn find_form_node(doc_handle: Handle, form: Handle) -> Option<(Handle, blitz_dom::NodeId)> {
    with_state(|s| find_node(s, form).filter(|(h, _, _)| *h == doc_handle).map(|(h, _, id)| (h, id)))
}

/// Serialize a form without sending it, as JSON (method, url, contentType, body).
pub(crate) fn serialize_form_json(doc_handle: Handle, form: Handle, submitter: Handle) -> Option<String> {
    let serialized = with_state(|s| {
        let (_, _, form_id) = find_node(s, form).filter(|(h, _, _)| *h == doc_handle)?;
        let sub_id = if submitter != 0 {
            find_node(s, submitter).filter(|(h, _, _)| *h == doc_handle).map(|(_, _, id)| id)
        } else { None };
        serialize_form(s, doc_handle, form_id, sub_id)
    })?;
    let body = String::from_utf8_lossy(&serialized.body).to_string();
    Some(serde_json::json!({
        "method": serialized.method,
        "url": serialized.url,
        "contentType": serialized.content_type,
        "body": body,
    }).to_string())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0xf) as usize] as char);
    }
    out
}

/// Export a form's data set as a JSON array of entries for `new FormData(form)`.
/// File bytes are hex-encoded so no extra C ABI buffer protocol is needed.
pub(crate) fn form_entries_json(doc_handle: Handle, form: Handle, submitter: Handle) -> Option<String> {
    let entries = with_state(|s| {
        let (_, _, form_id) = find_node(s, form).filter(|(h, _, _)| *h == doc_handle)?;
        let sub_id = if submitter != 0 {
            find_node(s, submitter).filter(|(h, _, _)| *h == doc_handle).map(|(_, _, id)| id)
        } else { None };
        let _ = s.engines.values().flat_map(|e| e.docs.iter())
            .find(|(h, _)| **h == doc_handle)?;
        Some(construct_entries(s, doc_handle, form_id, sub_id))
    })?;
    let items: Vec<serde_json::Value> = entries.into_iter().map(|entry| match entry.value {
        FormValue::Text(value) => serde_json::json!({
            "name": entry.name,
            "kind": "text",
            "value": value,
        }),
        FormValue::File { filename, content_type, bytes } => serde_json::json!({
            "name": entry.name,
            "kind": "file",
            "filename": filename,
            "type": content_type,
            "bytes": hex_encode(&bytes),
        }),
    }).collect();
    Some(serde_json::to_string(&items).unwrap_or_else(|_| "[]".to_string()))
}

/// Submit a form through the async HTTP bridge; returns the request id (0 = no submission).
pub(crate) fn submit_form(doc_handle: Handle, form: Handle, submitter: Handle) -> Handle {
    let serialized = with_state(|s| {
        let (_, _, form_id) = find_node(s, form).filter(|(h, _, _)| *h == doc_handle)?;
        let sub_id = if submitter != 0 {
            find_node(s, submitter).filter(|(h, _, _)| *h == doc_handle).map(|(_, _, id)| id)
        } else { None };
        serialize_form(s, doc_handle, form_id, sub_id)
    });
    let Some(serialized) = serialized else { return 0 };
    let headers = if serialized.content_type.is_empty() {
        "[]".to_string()
    } else {
        serde_json::json!([["Content-Type", serialized.content_type]]).to_string()
    };
    crate::fetch::start_fetch(
        doc_handle,
        serialized.method,
        serialized.url,
        headers,
        serialized.body,
    )
}

/// Reset controls in `form` and clear selected files/UA labels.
pub(crate) fn reset_form(doc_handle: Handle, form: Handle) {
    let Some((_, form_id)) = find_form_node(doc_handle, form) else { return };
    let file_inputs: Vec<Handle> = with_state(|s| {
        let engines = &s.engines;
        let dirty_values = &mut s.dirty_values;
        let Some(ds) = engines.values().flat_map(|e| e.docs.iter())
            .find(|(h, _)| **h == doc_handle)
            .map(|(_, ds)| ds)
        else { return Vec::new() };
        let mut out = Vec::new();
        let mut keys = Vec::new();
        for id in TreeTraverser::new(&ds.doc) {
            if find_form_owner(&ds.doc, id) != Some(form_id) {
                continue;
            }
            let Some(h) = ds.nodes.node_id_to_handle(id) else { continue };
            keys.push((doc_handle, h));
            if ds.doc.get_node(id).is_some_and(|n| {
                n.data.downcast_element().is_some_and(|el| {
                    el.name.local == local_name!("input") && el.attr(local_name!("type")) == Some("file")
                })
            }) {
                out.push(h);
            }
        }
        for key in &keys {
            dirty_values.remove(key);
        }
        out
    });
    with_state(|s| {
        let Some((_, ds)) = s.engines.values_mut()
            .flat_map(|e| e.docs.iter_mut())
            .find(|(h, _)| **h == doc_handle)
        else { return };
        // Restore default values directly from attributes: Blitz's own
        // `reset_form` relies on `controls_to_form`, which may lag behind
        // nodes created or mutated through the C ABI.
        let restorations: Vec<(blitz_dom::NodeId, String, bool)> = {
            let doc = &ds.doc;
            let mut out = Vec::new();
            for id in TreeTraverser::new(doc) {
                if find_form_owner(doc, id) != Some(form_id) {
                    continue;
                }
                let Some(node) = doc.get_node(id) else { continue };
                let Some(el) = node.data.downcast_element() else { continue };
                if el.text_input_data().is_some() {
                    let value = if el.name.local == local_name!("textarea") {
                        node.text_content()
                    } else {
                        el.attr(local_name!("value")).unwrap_or("").to_string()
                    };
                    out.push((id, value, false));
                } else if el.checkbox_input_checked().is_some() {
                    out.push((id, String::new(), true));
                }
            }
            out
        };
        for (id, value, is_checkbox) in restorations {
            if let Some(node) = ds.doc.get_node_mut(id) {
                if let Some(el) = node.data.downcast_element_mut() {
                    if is_checkbox {
                        let default = el.has_attr(local_name!("checked"));
                        el.set_checkbox_input_checked(default);
                    } else if let Some(input) = el.text_input_data_mut() {
                        input.editor.set_text(&value);
                    }
                }
            }
        }
    });
    for handle in file_inputs {
        apply_selected_files(doc_handle, handle, Vec::new());
        update_file_input_label(handle, 0, "");
    }
}

/// Default action for a non-cancelled `click` on a submit/reset button.
pub(crate) fn form_click_event(event: &QueuedEvent) -> Option<QueuedEvent> {
    with_state(|s| {
        let (doc_handle, engine, id) = find_node(s, event.target)?;
        if doc_handle != event.doc {
            return None;
        }
        let ds = s.engines.get(&engine)?.docs.get(&doc_handle)?;
        let node = ds.doc.get_node(id)?;
        let el = node.data.downcast_element()?;
        let (name, submitter) = if is_submit_button(el) {
            ("submit", event.target)
        } else if is_reset_button(el) {
            ("reset", 0)
        } else {
            return None;
        };
        let form_id = find_form_owner(&ds.doc, id)?;
        let form_handle = ds.nodes.node_id_to_handle(form_id)?;
        let chain = ds.doc.node_chain(form_id).iter()
            .filter_map(|nid| ds.nodes.node_id_to_handle(*nid))
            .collect();
        Some(QueuedEvent {
            name: name.to_string(),
            target: form_handle,
            chain,
            submitter,
            bubbles: true,
            ..event.clone()
        })
    })
}

c_fn! {
    /// Submit a form (including selected file entries) via the async HTTP bridge.
    blitz_document_submit_form(doc: Handle, form: Handle, submitter: Handle) -> Handle {
        submit_form(doc, form, submitter)
    }
}

c_fn! {
    /// Serialize a form as JSON without sending the request.
    blitz_document_serialize_form(
        doc: Handle,
        form: Handle,
        submitter: Handle,
        out: *mut u8,
        cap: usize,
    ) -> i32 {
        let Some(json) = serialize_form_json(doc, form, submitter) else {
            return ERR_NOT_FOUND;
        };
        write_bytes(json.as_bytes(), out, cap)
    }
}

c_fn! {
    /// Reset a form's controls and file inputs.
    blitz_document_reset_form(doc: Handle, form: Handle) -> () {
        reset_form(doc, form);
    }
}

c_fn! {
    /// Export a form's data set as JSON entries (file bytes hex-encoded).
    blitz_document_form_entries(
        doc: Handle,
        form: Handle,
        submitter: Handle,
        out: *mut u8,
        cap: usize,
    ) -> i32 {
        let Some(json) = form_entries_json(doc, form, submitter) else {
            return ERR_NOT_FOUND;
        };
        write_bytes(json.as_bytes(), out, cap)
    }
}

