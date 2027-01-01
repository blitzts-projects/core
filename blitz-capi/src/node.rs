//! DOM node C ABI exports.

use std::ffi::c_void;

use blitz_dom::{LocalName, NodeData, QualName, ScrollBehavior, ScrollLogicalPosition, local_name, ns};

use crate::c_fn;
use crate::document::find_doc;
use crate::state::{
    Callback, ERR_NOT_FOUND, Handle, ListenerFn, in_str, mark_layout_reason, out_slice, with_state,
    write_bytes,
};

/// React/JSX spells hyphenated SVG attributes in camelCase (`strokeWidth`,
/// `strokeLinecap`, ...). HTML's SVG attribute case-adjustment maps those to
/// their canonical hyphenated names; DOM `setAttribute` bypasses the parser, so
/// we must apply the same mapping or usvg ignores the attribute and falls back
/// to defaults (e.g. a 1px hairline stroke).
fn normalize_svg_attr(name: &str) -> &str {
    match name {
        "alignmentBaseline" => "alignment-baseline",
        "baselineShift" => "baseline-shift",
        "clipPath" => "clip-path",
        "clipRule" => "clip-rule",
        "colorInterpolation" => "color-interpolation",
        "colorInterpolationFilters" => "color-interpolation-filters",
        "colorProfile" => "color-profile",
        "colorRendering" => "color-rendering",
        "dominantBaseline" => "dominant-baseline",
        "enableBackground" => "enable-background",
        "fillOpacity" => "fill-opacity",
        "fillRule" => "fill-rule",
        "floodColor" => "flood-color",
        "floodOpacity" => "flood-opacity",
        "fontFamily" => "font-family",
        "fontSize" => "font-size",
        "fontSizeAdjust" => "font-size-adjust",
        "fontStretch" => "font-stretch",
        "fontStyle" => "font-style",
        "fontVariant" => "font-variant",
        "fontWeight" => "font-weight",
        "glyphOrientationHorizontal" => "glyph-orientation-horizontal",
        "glyphOrientationVertical" => "glyph-orientation-vertical",
        "imageRendering" => "image-rendering",
        "letterSpacing" => "letter-spacing",
        "lightingColor" => "lighting-color",
        "markerEnd" => "marker-end",
        "markerMid" => "marker-mid",
        "markerStart" => "marker-start",
        "pointerEvents" => "pointer-events",
        "shapeRendering" => "shape-rendering",
        "stopColor" => "stop-color",
        "stopOpacity" => "stop-opacity",
        "strokeDasharray" => "stroke-dasharray",
        "strokeDashoffset" => "stroke-dashoffset",
        "strokeLinecap" => "stroke-linecap",
        "strokeLinejoin" => "stroke-linejoin",
        "strokeMiterlimit" => "stroke-miterlimit",
        "strokeOpacity" => "stroke-opacity",
        "strokeWidth" => "stroke-width",
        "textAnchor" => "text-anchor",
        "textDecoration" => "text-decoration",
        "textRendering" => "text-rendering",
        "unicodeBidi" => "unicode-bidi",
        "vectorEffect" => "vector-effect",
        "wordSpacing" => "word-spacing",
        "writingMode" => "writing-mode",
        _ => name,
    }
}

fn is_svg_element(ds: &crate::state::DocumentState, id: blitz_dom::NodeId) -> bool {
    ds.doc
        .get_node(id)
        .and_then(|n| n.data.downcast_element())
        .is_some_and(|el| el.name.ns == ns!(svg))
}

c_fn! {
    /// Write the node's tag name into `out`.
    blitz_node_tag(node: Handle, out: *mut u8, cap: usize) -> i32 {
        let tag = find_in_all(|ds| {
            let id = ds.id(node)?;
            let n = ds.doc.get_node(id)?;
            n.data.downcast_element().map(|e| e.name.local.to_string())
        });
        match tag {
            Some(tag) => write_bytes(tag.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

/// Look up a node across all live documents. Used by node-level exports where
/// the C signature receives only a node handle.
fn find_in_all<R>(f: impl Fn(&mut crate::state::DocumentState) -> Option<R>) -> Option<R> {
    with_state(|s| {
        for engine in s.engines.values_mut() {
            for ds in engine.docs.values_mut() {
                if let Some(value) = f(ds) {
                    return Some(value);
                }
            }
        }
        None
    })
}

c_fn! {
    /// Write the node's `id` attribute into `out`.
    blitz_node_id(node: Handle, out: *mut u8, cap: usize) -> i32 {
        let value = find_in_all(|ds| {
            let n = ds.doc.get_node(ds.id(node)?)?;
            n.attr(local_name!("id")).map(str::to_string)
        });
        match value {
            Some(value) => write_bytes(value.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Write the node's text content into `out`.
    blitz_node_text(node: Handle, out: *mut u8, cap: usize) -> i32 {
        let value = find_in_all(|ds| {
            let n = ds.doc.get_node(ds.id(node)?)?;
            Some(n.text_content())
        });
        match value {
            Some(value) => write_bytes(value.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Replace the node's text content.
    blitz_node_set_text(node: Handle, text_ptr: *const u8, text_len: usize) -> () {
        let Some(text) = (unsafe { in_str(text_ptr, text_len) }) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let is_text_like = matches!(
                ds.doc.get_node(id).map(|n| &n.data),
                Some(NodeData::Text(_) | NodeData::Comment { .. })
            );
            let mut mutr = ds.doc.mutate();
            if is_text_like {
                mutr.set_node_text(id, text);
            } else {
                for child in mutr.child_ids(id) {
                    mutr.remove_node(child);
                }
                if !text.is_empty() {
                    let text_id = mutr.create_text_node(text);
                    mutr.append_children(id, &[text_id]);
                }
            }
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Write the node's serialized inner HTML into `out`.
    blitz_node_inner_html(node: Handle, out: *mut u8, cap: usize) -> i32 {
        let html = find_in_all(|ds| {
            let id = ds.id(node)?;
            let mut html = String::new();
            for child_id in &ds.doc.get_node(id)?.children {
                if let Some(child) = ds.doc.get_node(*child_id) {
                    child.write_outer_html(&mut html);
                }
            }
            Some(html)
        });
        match html {
            Some(html) => write_bytes(html.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Replace the node's inner HTML.
    blitz_node_set_inner_html(node: Handle, html_ptr: *const u8, html_len: usize) -> () {
        let Some(html) = (unsafe { in_str(html_ptr, html_len) }) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let mut mutr = ds.doc.mutate();
            for child in mutr.child_ids(id) {
                mutr.remove_node(child);
            }
            mutr.set_inner_html(id, html);
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Write an attribute value into `out`.
    blitz_node_get_attribute(
        node: Handle,
        name_ptr: *const u8,
        name_len: usize,
        out: *mut u8,
        cap: usize,
    ) -> i32 {
        let Some(name) = (unsafe { in_str(name_ptr, name_len) }) else {
            return ERR_NOT_FOUND;
        };
        let value = find_in_all(|ds| {
            let n = ds.doc.get_node(ds.id(node)?)?;
            n.attr(LocalName::from(name)).map(str::to_string)
        });
        match value {
            Some(value) => write_bytes(value.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Set an attribute on the node.
    blitz_node_set_attribute(
        node: Handle,
        name_ptr: *const u8,
        name_len: usize,
        value_ptr: *const u8,
        value_len: usize,
    ) -> () {
        let (Some(name), Some(value)) = (
            unsafe { in_str(name_ptr, name_len) },
            unsafe { in_str(value_ptr, value_len) },
        ) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let attr = if is_svg_element(ds, id) {
                normalize_svg_attr(name)
            } else {
                name
            };
            let mut mutr = ds.doc.mutate();
            mutr.set_attribute(id, QualName::new(None, ns!(), LocalName::from(attr)), value);
            mutr.flush();
            drop(mutr);
            // Keep form control state in sync when React/Vue set `value` or
            // `checked` through the generic setAttribute path.
            if attr == "value" || attr == "checked" {
                if let Some(n) = ds.doc.get_node_mut(id) {
                    if let Some(el) = n.data.downcast_element_mut() {
                        if attr == "value" {
                            if let Some(input) = el.text_input_data_mut() {
                                input.editor.set_text(value);
                            }
                        } else if el.checkbox_input_checked().is_some() {
                            el.set_checkbox_input_checked(true);
                        }
                    }
                }
            }
            Some(())
        });
        if name == "value" {
            with_state(|s| {
                let engines = &s.engines;
                let dirty_values = &mut s.dirty_values;
                for (&doc_handle, ds) in engines.values().flat_map(|e| e.docs.iter()) {
                    if ds.nodes.node_id(node).is_some() {
                        dirty_values.remove(&(doc_handle, node));
                        break;
                    }
                }
            });
        }
        if name == "type" && value == "file" {
            crate::form::ensure_file_input_ua(node);
        }
    }
}

c_fn! {
    /// Remove an attribute from the node.
    blitz_node_remove_attribute(node: Handle, name_ptr: *const u8, name_len: usize) -> () {
        let Some(name) = (unsafe { in_str(name_ptr, name_len) }) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let attr = if is_svg_element(ds, id) {
                normalize_svg_attr(name)
            } else {
                name
            };
            let mut mutr = ds.doc.mutate();
            mutr.clear_attribute(
                id,
                QualName::new(None, ns!(), LocalName::from(attr)),
            );
            mutr.flush();
            drop(mutr);
            if name == "checked" {
                if let Some(n) = ds.doc.get_node_mut(id) {
                    if let Some(el) = n.data.downcast_element_mut() {
                        if el.checkbox_input_checked().is_some() {
                            el.set_checkbox_input_checked(false);
                        }
                    }
                }
            }
            Some(())
        });
    }
}

c_fn! {
    /// Set an inline style property.
    blitz_node_set_style(
        node: Handle,
        name_ptr: *const u8,
        name_len: usize,
        value_ptr: *const u8,
        value_len: usize,
    ) -> () {
        let (Some(name), Some(value)) = (
            unsafe { in_str(name_ptr, name_len) },
            unsafe { in_str(value_ptr, value_len) },
        ) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let mut mutr = ds.doc.mutate();
            mutr.set_style_property(id, name, value);
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Remove an inline style property.
    blitz_node_remove_style(node: Handle, name_ptr: *const u8, name_len: usize) -> () {
        let Some(name) = (unsafe { in_str(name_ptr, name_len) }) else {
            return;
        };
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let mut mutr = ds.doc.mutate();
            mutr.remove_style_property(id, name);
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Write a computed style property value into `out`.
    blitz_node_computed_style(
        node: Handle,
        name_ptr: *const u8,
        name_len: usize,
        out: *mut u8,
        cap: usize,
    ) -> i32 {
        let Some(name) = (unsafe { in_str(name_ptr, name_len) }) else {
            return ERR_NOT_FOUND;
        };
        let value = find_in_all(|ds| {
            let id = ds.id(node)?;
            ds.doc.resolve_at_frame_time();
            Some(ds.doc.resolved_style_value(id, &name.trim().to_ascii_lowercase()))
        });
        match value {
            Some(value) => write_bytes(value.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Return the parent node handle, or 0.
    blitz_node_parent(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let parent = ds.doc.mutate().parent_id(id)?;
            ds.handle(parent);
            ds.nodes.node_id_to_handle(parent)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Return the first child node handle, or 0.
    blitz_node_first_child(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let child = *ds.doc.mutate().child_ids(id).first()?;
            ds.handle(child);
            ds.nodes.node_id_to_handle(child)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Return the last child node handle, or 0.
    blitz_node_last_child(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let child = *ds.doc.mutate().child_ids(id).last()?;
            ds.handle(child);
            ds.nodes.node_id_to_handle(child)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Return the previous sibling node handle, or 0.
    blitz_node_previous_sibling(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let mutr = ds.doc.mutate();
            let parent = mutr.parent_id(id)?;
            let siblings = mutr.child_ids(parent);
            let prev = siblings[..siblings.iter().position(|&c| c == id)?]
                .last()
                .copied()?;
            drop(mutr);
            ds.handle(prev);
            ds.nodes.node_id_to_handle(prev)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Return the next sibling node handle, or 0.
    blitz_node_next_sibling(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let mutr = ds.doc.mutate();
            let parent = mutr.parent_id(id)?;
            let siblings = mutr.child_ids(parent);
            let next = *siblings.get(siblings.iter().position(|&c| c == id)? + 1)?;
            drop(mutr);
            ds.handle(next);
            ds.nodes.node_id_to_handle(next)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Create an element in `doc`.
    blitz_node_create_element(doc: Handle, tag_ptr: *const u8, tag_len: usize) -> Handle {
        let Some(tag) = (unsafe { in_str(tag_ptr, tag_len) }) else {
            return 0;
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            let id = {
                let mut mutr = ds.doc.mutate();
                let id = mutr.create_element(
                    QualName::new(None, ns!(html), LocalName::from(tag)),
                    Vec::new(),
                );
                mutr.flush();
                id
            };
            ds.handle(id)
        })
    }
}

c_fn! {
    /// Create an element in `doc` with an explicit namespace URI.
    /// SVG elements must carry `ns!(svg)` for Blitz's SVG rendering path;
    /// all other namespaces fall back to HTML.
    blitz_node_create_element_ns(
        doc: Handle,
        ns_ptr: *const u8,
        ns_len: usize,
        tag_ptr: *const u8,
        tag_len: usize,
    ) -> Handle {
        let (Some(ns_uri), Some(tag)) = (
            unsafe { in_str(ns_ptr, ns_len) },
            unsafe { in_str(tag_ptr, tag_len) },
        ) else {
            return 0;
        };
        let ns = if ns_uri == "http://www.w3.org/2000/svg" {
            ns!(svg)
        } else {
            ns!(html)
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            let id = {
                let mut mutr = ds.doc.mutate();
                let id = mutr.create_element(
                    QualName::new(None, ns, LocalName::from(tag)),
                    Vec::new(),
                );
                mutr.flush();
                id
            };
            ds.handle(id)
        })
    }
}

c_fn! {
    /// Create a text node in `doc`.
    blitz_node_create_text(doc: Handle, text_ptr: *const u8, text_len: usize) -> Handle {
        let Some(text) = (unsafe { in_str(text_ptr, text_len) }) else {
            return 0;
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            let id = {
                let mut mutr = ds.doc.mutate();
                let id = mutr.create_text_node(text);
                mutr.flush();
                id
            };
            ds.handle(id)
        })
    }
}

c_fn! {
    /// Create a comment node in `doc`.
    blitz_node_create_comment(doc: Handle, text_ptr: *const u8, text_len: usize) -> Handle {
        let Some(text) = (unsafe { in_str(text_ptr, text_len) }) else {
            return 0;
        };
        with_state(|s| {
            let Some(ds) = find_doc(s, doc) else {
                return 0;
            };
            let id = {
                let mut mutr = ds.doc.mutate();
                let id = mutr.create_comment_node(text);
                mutr.flush();
                id
            };
            ds.handle(id)
        })
    }
}

c_fn! {
    /// Append `child` to `parent`.
    blitz_node_append_child(parent: Handle, child: Handle) -> () {
        find_in_all(|ds| {
            let (p, c) = (ds.id(parent)?, ds.id(child)?);
            let mut mutr = ds.doc.mutate();
            mutr.remove_node(c);
            mutr.append_children(p, &[c]);
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Insert `child` before `before` under `parent` (0 appends).
    blitz_node_insert_before(parent: Handle, child: Handle, before: Handle) -> () {
        find_in_all(|ds| {
            let (p, c) = (ds.id(parent)?, ds.id(child)?);
            let b = if before == 0 { None } else { ds.id(before) };
            let mut mutr = ds.doc.mutate();
            mutr.remove_node(c);
            if before == 0 {
                mutr.append_children(p, &[c]);
            } else if let Some(b) = b {
                mutr.insert_nodes_before(b, &[c]);
            }
            mutr.flush();
            Some(())
        });
    }
}

c_fn! {
    /// Remove `child` from `parent`.
    blitz_node_remove_child(parent: Handle, child: Handle) -> () {
        find_in_all(|ds| {
            let (p, c) = (ds.id(parent)?, ds.id(child)?);
            let mut mutr = ds.doc.mutate();
            if mutr.child_ids(p).contains(&c) {
                mutr.remove_node(c);
                mutr.flush();
            }
            Some(())
        });
    }
}

c_fn! {
    /// Deep-clone a node.
    blitz_node_clone(node: Handle) -> Handle {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let cloned = ds.doc.mutate().deep_clone_node(id);
            ds.handle(cloned);
            ds.nodes.node_id_to_handle(cloned)
        })
        .unwrap_or(0)
    }
}

c_fn! {
    /// Write layout bounds `[x, y, width, height]` as 4 f32 into `out`.
    blitz_node_bounds(node: Handle, out: *mut u8, cap: usize) -> bool {
        if cap < 16 {
            return false;
        }
        let bounds = find_in_all(|ds| {
            let id = ds.id(node)?;
            let n = ds.doc.get_node(id)?;
            let pos = n.absolute_position(n.scroll_offset().x as f32, n.scroll_offset().y as f32);
            let size = n.final_layout().size;
            Some([pos.x, pos.y, size.width, size.height])
        });
        let Some(bounds) = bounds else {
            return false;
        };
        // SAFETY: caller promised `out` has at least `cap >= 16` writable bytes.
        let bytes = unsafe { out_slice(out, 16) };
        for (i, value) in bounds.iter().enumerate() {
            bytes[i * 4..i * 4 + 4].copy_from_slice(&value.to_ne_bytes());
        }
        true
    }
}

c_fn! {
    /// Return true if the node is an element.
    blitz_node_is_element(node: Handle) -> bool {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            Some(matches!(ds.doc.get_node(id)?.data, NodeData::Element(_)))
        })
        .unwrap_or(false)
    }
}

c_fn! {
    /// Return true if the node is a text node.
    blitz_node_is_text(node: Handle) -> bool {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            Some(matches!(ds.doc.get_node(id)?.data, NodeData::Text(_)))
        })
        .unwrap_or(false)
    }
}

c_fn! {
    /// Register a retained DOM event listener on `node` for `event` (bubble phase).
    blitz_node_add_event_listener(
        node: Handle,
        event_ptr: *const u8,
        event_len: usize,
        func: Option<ListenerFn>,
        ctx: *mut c_void,
    ) -> () {
        blitz_node_add_event_listener_ex(node, event_ptr, event_len, func, ctx, 0);
    }
}

c_fn! {
    /// Register a retained DOM event listener with capture flag (0=bubble, 1=capture).
    blitz_node_add_event_listener_ex(
        node: Handle,
        event_ptr: *const u8,
        event_len: usize,
        func: Option<ListenerFn>,
        ctx: *mut c_void,
        capture: u32,
    ) -> () {
        let (Some(event), Some(func)) = (
            unsafe { in_str(event_ptr, event_len) },
            func,
        ) else {
            return;
        };
        with_state(|s| {
            for engine in s.engines.values_mut() {
                for ds in engine.docs.values_mut() {
                    if ds.id(node).is_some() {
                        ds.listeners.insert(
                            (node, event.to_string(), capture != 0),
                            Callback::<ListenerFn> { func, ctx },
                        );
                        return;
                    }
                }
            }
        });
    }
}

c_fn! {
    /// Remove the retained DOM event listeners registered on `node` for `event`.
    blitz_node_remove_event_listener(node: Handle, event_ptr: *const u8, event_len: usize) -> () {
        blitz_node_remove_event_listener_ex(node, event_ptr, event_len, 0);
        blitz_node_remove_event_listener_ex(node, event_ptr, event_len, 1);
    }
}

c_fn! {
    /// Remove retained DOM event listeners on `node` for `event` in one phase
    /// (0=bubble, 1=capture).
    blitz_node_remove_event_listener_ex(
        node: Handle,
        event_ptr: *const u8,
        event_len: usize,
        capture: u32,
    ) -> () {
        let Some(event) = (unsafe { in_str(event_ptr, event_len) }) else {
            return;
        };
        with_state(|s| {
            for engine in s.engines.values_mut() {
                for ds in engine.docs.values_mut() {
                    ds.listeners.remove(&(node, event.to_string(), capture != 0));
                }
            }
        });
    }
}

/// Whether an element holds a text control value (as opposed to a button or
/// checkbox whose `value` attribute is its label/submission value).
fn is_text_control(el: &blitz_dom::ElementData) -> bool {
    let tag = el.name.local.to_string();
    match tag.as_str() {
        "textarea" => true,
        "input" => !matches!(
            el.attr(local_name!("type")),
            Some("button" | "submit" | "reset" | "checkbox" | "radio" | "file" | "image")
        ),
        _ => false,
    }
}

c_fn! {
    /// Write a form control's current value into `out` (text inputs, textareas,
    /// and `value` attributes on other elements).
    blitz_node_get_value(node: Handle, out: *mut u8, cap: usize) -> i32 {
        let value = with_state(|s| {
            let engines = &s.engines;
            let dirty_values = &s.dirty_values;
            for (&doc_handle, ds) in engines.values().flat_map(|e| e.docs.iter()) {
                let Some(id) = ds.nodes.node_id(node) else { continue };
                if let Some(dirty) = dirty_values.get(&(doc_handle, node)) {
                    return Some(dirty.clone());
                }
                let Some(n) = ds.doc.get_node(id) else { continue };
                let Some(el) = n.data.downcast_element() else { continue };
                if let Some(input) = el.text_input_data() {
                    return Some(input.editor.raw_text().to_string());
                }
                return el.attr(local_name!("value")).map(|v| v.to_string());
            }
            None
        });
        match value {
            Some(value) => write_bytes(value.as_bytes(), out, cap),
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Set a form control's current (dirty) value without changing its default
    /// `value` attribute, so form reset restores the original default.
    blitz_node_set_value(node: Handle, value_ptr: *const u8, value_len: usize) -> () {
        let Some(value) = (unsafe { in_str(value_ptr, value_len) }) else {
            return;
        };
        with_state(|s| {
            let engines = &mut s.engines;
            let dirty_values = &mut s.dirty_values;
            for (&doc_handle, ds) in engines.values_mut().flat_map(|e| e.docs.iter_mut()) {
                let Some(id) = ds.nodes.node_id(node) else { continue };
                let info = ds.doc.get_node(id).and_then(|n| n.data.downcast_element())
                    .map(|el| (el.text_input_data().is_some(), is_text_control(el)));
                let Some((has_editor, is_text)) = info else { continue };
                if has_editor {
                    dirty_values.remove(&(doc_handle, node));
                    if let Some(el) = ds.doc.get_node_mut(id).and_then(|n| n.data.downcast_element_mut()) {
                        if let Some(input) = el.text_input_data_mut() {
                            input.editor.set_text(value);
                        }
                    }
                    return;
                }
                if is_text {
                    dirty_values.insert((doc_handle, node), value.to_string());
                    return;
                }
                let mut mutr = ds.doc.mutate();
                mutr.set_attribute(
                    id,
                    QualName::new(None, ns!(), LocalName::from("value")),
                    value,
                );
                mutr.flush();
                return;
            }
        });
    }
}

c_fn! {
    /// Return whether a checkbox or radio input is checked.
    blitz_node_get_checked(node: Handle) -> bool {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            let n = ds.doc.get_node(id)?;
            let el = n.data.downcast_element()?;
            el.checkbox_input_checked()
        }).unwrap_or(false)
    }
}

c_fn! {
    /// Set a checkbox or radio input's checkedness.
    blitz_node_set_checked(node: Handle, checked: bool) -> () {
        with_state(|s| {
            for engine in s.engines.values_mut() {
                for ds in engine.docs.values_mut() {
                    let Some(id) = ds.id(node) else { continue };
                    let mut mutr = ds.doc.mutate();
                    if let Some(n) = mutr.doc.get_node_mut(id) {
                        if let Some(el) = n.data.downcast_element_mut() {
                            if el.checkbox_input_checked().is_some() {
                                el.set_checkbox_input_checked(checked);
                            }
                        }
                    }
                    mutr.flush();
                    return;
                }
            }
        });
    }
}

fn scroll_position(value: u32) -> ScrollLogicalPosition {
    match value {
        0 => ScrollLogicalPosition::Start,
        1 => ScrollLogicalPosition::Center,
        2 => ScrollLogicalPosition::End,
        _ => ScrollLogicalPosition::Nearest,
    }
}

c_fn! {
    /// Write viewport-relative layout metrics as 12 f64 into `out`:
    /// [x, y, width, height, client_width, client_height, scroll_width, scroll_height,
    ///  scroll_left, scroll_top, offset_left, offset_top].
    blitz_node_layout_metrics(node: Handle, out: *mut u8, cap: usize) -> bool {
        if cap < 96 {
            return false;
        }
        let values = find_in_all(|ds| {
            let id = ds.id(node)?;
            let n = ds.doc.get_node(id)?;
            let layout = n.final_layout();
            let pos = n.absolute_position(n.scroll_offset().x as f32, n.scroll_offset().y as f32);
            let viewport_scroll = ds.doc.viewport_scroll();
            let border = layout.border;
            let scrollbar = layout.scrollbar_size;
            let client_w = (layout.size.width - border.left - border.right - scrollbar.width).max(0.0);
            let client_h = (layout.size.height - border.top - border.bottom - scrollbar.height).max(0.0);
            let overflow = layout.scrollable_overflow_rect;
            let scroll_w = overflow.right().max(client_w);
            let scroll_h = overflow.bottom().max(client_h);
            let offset = n.scroll_offset();
            Some([
                pos.x as f64 - viewport_scroll.x,
                pos.y as f64 - viewport_scroll.y,
                layout.size.width as f64,
                layout.size.height as f64,
                client_w as f64,
                client_h as f64,
                scroll_w as f64,
                scroll_h as f64,
                offset.x,
                offset.y,
                layout.location.x as f64,
                layout.location.y as f64,
            ])
        });
        let Some(values) = values else {
            return false;
        };
        // SAFETY: caller promised `out` has at least `cap >= 96` writable bytes.
        let bytes = unsafe { out_slice(out, 96) };
        for (i, value) in values.iter().enumerate() {
            bytes[i * 8..i * 8 + 8].copy_from_slice(&value.to_ne_bytes());
        }
        true
    }
}

c_fn! {
    /// Enable or disable Blitz's native resize observation for `node`.
    blitz_node_observe_resize(node: Handle, enabled: bool) -> () {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            if enabled {
                ds.doc.observe_resize(id);
            } else {
                ds.doc.unobserve_resize(id);
            }
            Some(())
        });
    }
}

c_fn! {
    /// Scroll an element to an absolute offset in CSS pixels.
    blitz_node_scroll_to(node: Handle, x: f64, y: f64) -> () {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            ds.doc.scroll_to(id, x, y, ScrollBehavior::Instant);
            mark_layout_reason(ds.engine, crate::abi::LAYOUT_REASON_SCROLL);
            Some(())
        });
    }
}

c_fn! {
    /// Scroll the viewport so an element is visible.
    /// `block` / `inline`: 0=start, 1=center, 2=end, 3=nearest.
    blitz_node_scroll_into_view(node: Handle, block: u32, inline: u32) -> () {
        find_in_all(|ds| {
            let id = ds.id(node)?;
            ds.doc.scroll_into_view(
                id,
                ScrollBehavior::Instant,
                scroll_position(block),
                scroll_position(inline),
            );
            mark_layout_reason(ds.engine, crate::abi::LAYOUT_REASON_SCROLL);
            Some(())
        });
    }
}
