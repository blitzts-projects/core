//! Bridging `blitz-dom`'s `EventDriver` to scriptc retained callbacks.
//!
//! Events are collected while `EventDriver` holds `&mut BaseDocument` and
//! delivered to the scriptc closures only after the driver returns and the
//! document borrow has been released. That makes it safe for a scriptc
//! listener to call back into any `blitz_*` C ABI function and mutate the DOM.
//!
//! Delivery follows the DOM event phases (capture → target → bubble) over the
//! `node_chain` returned by Blitz. A listener callback returns `EVENT_FLAG_*`
//! bits so scriptc's `stopPropagation` / `stopImmediatePropagation` /
//! `preventDefault` control delivery here.

use blitz_dom::{Document, EventDriver, EventHandler};
use blitz_traits::events::{DomEvent, DomEventData, EventState};

use crate::abi::{EVENT_FLAG_PREVENT_DEFAULT, EVENT_FLAG_STOP_IMMEDIATE, EVENT_FLAG_STOP_PROPAGATION};
use crate::c_fn;
use crate::state::{
    Callback, Engine, EventFn, Handle, ListenerFn, NodeMap, State, emit_redraw, in_str, with_state,
};

const PHASE_CAPTURE: u32 = 1;
const PHASE_TARGET: u32 = 2;
const PHASE_BUBBLE: u32 = 3;

#[derive(Clone, Debug)]
pub struct QueuedEvent {
    pub engine: Handle,
    pub doc: Handle,
    pub target: Handle,
    pub chain: Vec<Handle>,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub key: u32,
    pub modifiers: u32,
    pub button: u32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub bubbles: bool,
    /// Handle of the submit button for `submit` events, otherwise 0.
    pub submitter: Handle,
}

pub(crate) struct Collector<'a> {
    engine: Handle,
    doc: Handle,
    nodes: &'a NodeMap,
    out: &'a mut Vec<QueuedEvent>,
    redraw: &'a mut bool,
    layout_reason: &'a mut u32,
}

impl EventHandler for Collector<'_> {
    fn handle_event(
        &mut self,
        chain: &[blitz_dom::NodeId],
        event: &mut DomEvent,
        _doc: &mut dyn Document,
        event_state: &mut EventState,
    ) {
        if event_state.redraw_is_requested() {
            *self.redraw = true;
        }
        // Form submit/reset default actions are driven from `flush_events`
        // after scriptc listeners have had a chance to call `preventDefault()`.
        if matches!(event.data, DomEventData::Submit(_) | DomEventData::Reset(_)) {
            event_state.prevent_default();
            return;
        }
        match event.data {
            DomEventData::Resize(_) | DomEventData::WindowResize(_) => {
                *self.layout_reason |= crate::abi::LAYOUT_REASON_RESIZE;
            }
            DomEventData::Scroll(_) | DomEventData::ScrollEnd(_) => {
                *self.layout_reason |= crate::abi::LAYOUT_REASON_SCROLL;
            }
            _ => {}
        }
        let mut handles = Vec::with_capacity(chain.len());
        for &id in chain {
            if let Some(h) = self.nodes.node_id_to_handle(id) {
                handles.push(h);
            }
        }
        let Some(target) = self.nodes.node_id_to_handle(event.target) else {
            return;
        };
        let (x, y, key, modifiers, button, delta_x, delta_y) = event_payload(event);
        self.out.push(QueuedEvent {
            engine: self.engine,
            doc: self.doc,
            target,
            chain: handles,
            name: event.name().to_string(),
            x,
            y,
            key,
            modifiers,
            button,
            delta_x,
            delta_y,
            bubbles: event.bubbles,
            submitter: 0,
        });
    }
}

fn event_payload(event: &DomEvent) -> (f32, f32, u32, u32, u32, f32, f32) {
    match &event.data {
        DomEventData::Click(p)
        | DomEventData::AuxClick(p)
        | DomEventData::DoubleClick(p)
        | DomEventData::ContextMenu(p)
        | DomEventData::PointerDown(p)
        | DomEventData::PointerUp(p)
        | DomEventData::PointerMove(p)
        | DomEventData::PointerOver(p)
        | DomEventData::PointerOut(p)
        | DomEventData::PointerEnter(p)
        | DomEventData::PointerLeave(p)
        | DomEventData::MouseDown(p)
        | DomEventData::MouseUp(p)
        | DomEventData::MouseMove(p)
        | DomEventData::MouseOver(p)
        | DomEventData::MouseOut(p)
        | DomEventData::MouseEnter(p)
        | DomEventData::MouseLeave(p) => {
            let button = p.button as u32;
            (p.client_x(), p.client_y(), button, p.mods.bits(), button, 0.0, 0.0)
        }
        DomEventData::KeyDown(k) | DomEventData::KeyUp(k) | DomEventData::KeyPress(k) => {
            (0.0, 0.0, k.key_code(), k.modifiers.bits(), 0, 0.0, 0.0)
        }
        DomEventData::Wheel(w) => {
            let (dx, dy) = w.delta.to_pixels(16.0);
            (
                w.coords.client_x,
                w.coords.client_y,
                0,
                w.mods.bits(),
                0,
                dx as f32,
                dy as f32,
            )
        }
        _ => (0.0, 0.0, 0, 0, 0, 0.0, 0.0),
    }
}

/// Run `drive` with a collecting `EventDriver`, then deliver all queued events
/// to scriptc callbacks once the document borrow has been released.
pub(crate) fn drive_events(
    engine: Handle,
    doc_handle: Handle,
    drive: impl for<'a> FnOnce(&mut EventDriver<Collector<'a>>),
) -> u32 {
    let collected = with_state(|s: &mut State| {
        let engine_state = s.engines.get_mut(&engine)?;
        let ds = engine_state.docs.get_mut(&doc_handle)?;
        let mut out = Vec::new();
        let mut redraw = false;
        let mut layout_reason = 0;
        {
            let collector = Collector {
                engine,
                doc: doc_handle,
                nodes: &ds.nodes,
                out: &mut out,
                redraw: &mut redraw,
                layout_reason: &mut layout_reason,
            };
            let mut driver = EventDriver::new(&mut ds.doc, collector);
            drive(&mut driver);
        }
        Some((out, redraw, layout_reason))
    });
    let mut reason = 0;
    if let Some((events, redraw, layout_reason)) = collected {
        reason = layout_reason;
        with_state(|s| {
            if let Some(engine) = s.engines.get_mut(&engine) {
                engine.pending_events.extend(events);
                engine.pending_redraw |= redraw;
                engine.pending_layout_reason |= layout_reason;
            }
        });
    }
    flush_events();
    emit_redraw(engine, doc_handle);
    reason
}

fn listener_for(
    event: &QueuedEvent,
    node: Handle,
    capture: bool,
) -> Option<Callback<ListenerFn>> {
    with_state(|s| {
        s.engines
            .get(&event.engine)
            .and_then(|e| e.docs.get(&event.doc))
            .and_then(|ds| ds.listeners.get(&(node, event.name.clone(), capture)).copied())
    })
}

fn invoke_listener(
    cb: Callback<ListenerFn>,
    event: &QueuedEvent,
    current: Handle,
    phase: u32,
    name: &[u8],
) -> u32 {
    (cb.func)(
        event.doc,
        event.target,
        current,
        name.as_ptr(),
        name.len(),
        event.x,
        event.y,
        event.key,
        event.modifiers,
        phase,
        event.button,
        event.delta_x,
        event.delta_y,
        cb.ctx,
    )
}

/// Deliver queued events to the engine-level callback and node listeners in
/// DOM capture → target → bubble order.
pub fn flush_events() {
    loop {
        let event = with_state(|s| {
            for engine in s.engines.values_mut() {
                if !engine.pending_events.is_empty() {
                    return Some(engine.pending_events.remove(0));
                }
            }
            None
        });
        let Some(event) = event else {
            break;
        };
        let name = event.name.as_bytes();

        let engine_cb: Option<Callback<EventFn>> = with_state(|s| {
            s.engines
                .get(&event.engine)
                .and_then(Engine::event_callback)
        });
        if let Some(cb) = engine_cb {
            (cb.func)(
                event.engine,
                event.doc,
                event.target,
                name.as_ptr(),
                name.len(),
                event.x,
                event.y,
                event.key,
                event.modifiers,
                cb.ctx,
            );
        }

        // `chain` is [target, parent, ..., root]. Capture walks it in reverse,
        // skipping the target; bubble walks it forward, skipping the target.
        let Some(&target) = event.chain.first() else {
            continue;
        };
        let mut stopped = false;
        let mut prevented = false;

        if event.chain.len() > 1 {
            for &node in event.chain.iter().skip(1).rev() {
                if let Some(cb) = listener_for(&event, node, true) {
                    let flags = invoke_listener(cb, &event, node, PHASE_CAPTURE, name);
                    prevented |= (flags & EVENT_FLAG_PREVENT_DEFAULT) != 0;
                    if (flags & (EVENT_FLAG_STOP_PROPAGATION | EVENT_FLAG_STOP_IMMEDIATE)) != 0 {
                        stopped = true;
                        break;
                    }
                }
            }
        }

        if !stopped {
            // At the target, capture and bubble listeners fire in registration
            // order; scriptc's aggregate callback observes that order itself.
            for &capture in &[true, false] {
                if let Some(cb) = listener_for(&event, target, capture) {
                    let flags = invoke_listener(cb, &event, target, PHASE_TARGET, name);
                    prevented |= (flags & EVENT_FLAG_PREVENT_DEFAULT) != 0;
                    if (flags & (EVENT_FLAG_STOP_PROPAGATION | EVENT_FLAG_STOP_IMMEDIATE)) != 0 {
                        stopped = true;
                        break;
                    }
                }
            }
        }

        if !stopped && event.bubbles {
            for &node in event.chain.iter().skip(1) {
                if let Some(cb) = listener_for(&event, node, false) {
                    let flags = invoke_listener(cb, &event, node, PHASE_BUBBLE, name);
                    prevented |= (flags & EVENT_FLAG_PREVENT_DEFAULT) != 0;
                    if (flags & (EVENT_FLAG_STOP_PROPAGATION | EVENT_FLAG_STOP_IMMEDIATE)) != 0 {
                        break;
                    }
                }
            }
        }
        if event.name == "click" && !prevented {
            let follow_up = crate::file::file_input_change_event(&event)
                .or_else(|| crate::form::form_click_event(&event));
            if let Some(next) = follow_up {
                with_state(|s| {
                    if let Some(engine) = s.engines.get_mut(&event.engine) {
                        engine.pending_events.push(next);
                    }
                });
            }
        }
        if !prevented && event.name == "submit" {
            crate::form::submit_form(event.doc, event.target, event.submitter);
        }
        if !prevented && event.name == "reset" {
            crate::form::reset_form(event.doc, event.target);
        }
    }
}

c_fn! {
    /// Dispatch a named cancelable/bubbling event on `node` through the DOM event queue.
    blitz_document_dispatch_event(
        doc: Handle,
        node: Handle,
        name_ptr: *const u8,
        name_len: usize,
        submitter: Handle,
    ) -> () {
        let Some(name) = (unsafe { in_str(name_ptr, name_len) }) else { return };
        let queued = with_state(|s| {
            let (doc_handle, engine, id) = crate::file::find_node(s, node)?;
            if doc_handle != doc {
                return None;
            }
            let ds = s.engines.get(&engine)?.docs.get(&doc_handle)?;
            let chain = ds.doc.node_chain(id).iter()
                .filter_map(|nid| ds.nodes.node_id_to_handle(*nid))
                .collect();
            Some(QueuedEvent {
                engine,
                doc,
                target: node,
                chain,
                name: name.to_string(),
                x: 0.0,
                y: 0.0,
                key: 0,
                modifiers: 0,
                button: 0,
                delta_x: 0.0,
                delta_y: 0.0,
                bubbles: true,
                submitter,
            })
        });
        if let Some(ev) = queued {
            with_state(|s| {
                if let Some(engine) = s.engines.get_mut(&ev.engine) {
                    engine.pending_events.push(ev);
                }
            });
            flush_events();
        }
    }
}
