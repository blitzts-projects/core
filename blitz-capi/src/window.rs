//! OS window presentation for the Blitz C ABI.
//!
//! The engine and document state stay thread-local on the scriptc thread. A
//! dedicated GUI thread owns the winit event loop and the softbuffer surface,
//! so `scriptc`'s own microtask/timer loop keeps driving React and Blitz while
//! the window stays visible. Frames travel to the GUI thread as RGBA8 buffers;
//! OS events travel back as a queue drained by `blitz_window_poll`.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;

use winit::application::ApplicationHandler;
#[cfg(target_os = "linux")]
use winit::platform::x11::EventLoopBuilderExtX11;
#[cfg(target_os = "windows")]
use winit::platform::windows::EventLoopBuilderExtWindows;
use winit::dpi::LogicalSize;
use winit::event::{ButtonSource, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::icon::{Icon, RgbaIcon};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::state::{
    ERR_INVALID_ARG, ERR_NOT_FOUND, ERR_RENDER_FAILED, Handle, in_str, next_doc_handle,
};

/// One RGBA8 frame to display.
#[derive(Clone)]
struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Window -> scriptc thread events.
#[derive(Clone, Debug)]
pub enum OsEvent {
    PointerMove { x: f32, y: f32 },
    PointerDown { x: f32, y: f32, button: u32 },
    PointerUp { x: f32, y: f32, button: u32 },
    Resize { width: u32, height: u32 },
    Close,
}

struct Shared {
    frame: Mutex<Option<Frame>>,
    events: Mutex<VecDeque<OsEvent>>,
    /// Pending title/icon updates (also used to seed the initial OS window).
    title: Mutex<Option<String>>,
    icon: Mutex<Option<Vec<u8>>>,
    closed: AtomicBool,
}

struct WindowApp {
    width: u32,
    height: u32,
    shared: Arc<Shared>,
    window: Option<Arc<dyn Window>>,
    surface: Option<softbuffer::Surface<Arc<dyn Window>, Arc<dyn Window>>>,
    _context: Option<softbuffer::Context<Arc<dyn Window>>>,
    cursor: (f32, f32),
}

impl WindowApp {
    /// Apply the latest title/icon requests from the scriptc thread. Safe to
    /// call before the window exists: pending values are consumed once created.
    fn apply_chrome(&mut self) {
        let title = self.shared.title.lock().ok().and_then(|mut t| t.take());
        if let (Some(title), Some(window)) = (title, &self.window) {
            window.set_title(&title);
        }
        let bytes = self.shared.icon.lock().ok().and_then(|mut i| i.take());
        if let (Some(bytes), Some(window)) = (bytes, &self.window) {
            if let Some(icon) = decode_icon(&bytes) {
                window.set_window_icon(Some(icon));
            }
        }
    }

    fn paint(&mut self) {
        let Some(frame) = self.shared.frame.lock().ok().and_then(|mut f| f.take()) else {
            return;
        };
        let (Some(surface), Some(window)) = (&mut self.surface, &self.window) else {
            return;
        };
        let (Some(width), Some(height)) =
            (NonZeroU32::new(frame.width), NonZeroU32::new(frame.height))
        else {
            return;
        };
        let Ok(()) = surface.resize(width, height) else {
            return;
        };
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        // softbuffer expects 0x00RRGGBB pixels; Blitz renders RGBA8.
        let pixels: Vec<u32> = frame
            .rgba
            .chunks_exact(4)
            .map(|c| ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32))
            .collect();
        let count = buffer.len().min(pixels.len());
        buffer[..count].copy_from_slice(&pixels[..count]);
        if buffer.present().is_ok() {
            window.request_redraw();
        }
    }

    fn push(&self, event: OsEvent) {
        if let Ok(mut events) = self.shared.events.lock() {
            events.push_back(event);
        }
    }
}

impl ApplicationHandler for WindowApp {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let initial_title = self.shared.title.lock().ok().and_then(|mut t| t.take());
        let mut attrs = WindowAttributes::default()
            .with_surface_size(LogicalSize::new(self.width, self.height));
        if let Some(title) = &initial_title {
            attrs = attrs.with_title(title.clone());
        }
        let Ok(window) = event_loop.create_window(attrs) else {
            self.shared.closed.store(true, Ordering::SeqCst);
            event_loop.exit();
            return;
        };
        let window: Arc<dyn Window> = Arc::from(window);
        let Ok(context) = softbuffer::Context::new(window.clone()) else {
            self.shared.closed.store(true, Ordering::SeqCst);
            event_loop.exit();
            return;
        };
        let Ok(surface) = softbuffer::Surface::new(&context, window.clone()) else {
            self.shared.closed.store(true, Ordering::SeqCst);
            event_loop.exit();
            return;
        };
        self.window = Some(window);
        self._context = Some(context);
        self.surface = Some(surface);
        self.apply_chrome();
    }

    fn proxy_wake_up(&mut self, _event_loop: &dyn ActiveEventLoop) {
        self.apply_chrome();
        self.paint();
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().is_none_or(|w| w.id() != window_id) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.shared.closed.store(true, Ordering::SeqCst);
                self.push(OsEvent::Close);
                // Drop the surface/window before exiting (winit 0.31 issue #4135).
                self.surface = None;
                self._context = None;
                self.window = None;
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => self.paint(),
            WindowEvent::PointerMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                self.push(OsEvent::PointerMove {
                    x: self.cursor.0,
                    y: self.cursor.1,
                });
            }
            WindowEvent::PointerButton {
                state,
                position,
                button,
                ..
            } => {
                let b = match button {
                    ButtonSource::Mouse(MouseButton::Left) => 0,
                    ButtonSource::Mouse(MouseButton::Middle) => 1,
                    ButtonSource::Mouse(MouseButton::Right) => 2,
                    _ => 0,
                };
                let (x, y) = (position.x as f32, position.y as f32);
                self.cursor = (x, y);
                match state {
                    ElementState::Pressed => self.push(OsEvent::PointerDown { x, y, button: b }),
                    ElementState::Released => self.push(OsEvent::PointerUp { x, y, button: b }),
                }
            }
            WindowEvent::SurfaceResized(size) => {
                self.push(OsEvent::Resize {
                    width: size.width,
                    height: size.height,
                });
            }
            _ => {}
        }
    }
}

/// Decode a PNG (or an ICO containing a PNG frame) into a winit window icon.
fn decode_icon(bytes: &[u8]) -> Option<Icon> {
    const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.starts_with(PNG_MAGIC) {
        return decode_png(bytes);
    }
    // ICO: 6-byte header followed by 16-byte directory entries. Favicons
    // commonly embed a PNG payload; decode that without pulling in an ico crate.
    if bytes.len() >= 22 && bytes[2] == 1 && bytes[3] == 0 {
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        for i in 0..count.min(64) {
            let entry = 6 + i * 16;
            if entry + 16 > bytes.len() {
                break;
            }
            let size = u32::from_le_bytes(bytes[entry + 8..entry + 12].try_into().ok()?) as usize;
            let offset = u32::from_le_bytes(bytes[entry + 12..entry + 16].try_into().ok()?) as usize;
            let end = offset.checked_add(size)?;
            if let Some(frame) = bytes.get(offset..end) {
                if frame.starts_with(PNG_MAGIC) {
                    if let Some(icon) = decode_png(frame) {
                        return Some(icon);
                    }
                }
            }
        }
    }
    None
}

fn decode_png(bytes: &[u8]) -> Option<Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let pixels = &buf[..info.buffer_size()];
    let (width, height) = (info.width, info.height);
    if width == 0 || height == 0 {
        return None;
    }
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(pixels),
        png::ColorType::Rgb => {
            for c in pixels.chunks_exact(3) {
                rgba.push(c[0]);
                rgba.push(c[1]);
                rgba.push(c[2]);
                rgba.push(255);
            }
        }
        _ => return None,
    }
    let max_side = 64u32;
    if width > max_side || height > max_side {
        let scale = max_side as f32 / width.max(height) as f32;
        let nw = ((width as f32 * scale).round() as u32).max(1);
        let nh = ((height as f32 * scale).round() as u32).max(1);
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            let sy = ((y * height) / nh) as usize;
            for x in 0..nw {
                let sx = ((x * width) / nw) as usize;
                let src = (sy * width as usize + sx) * 4;
                let dst = (y as usize * nw as usize + x as usize) * 4;
                out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
            }
        }
        Some(Icon::from(RgbaIcon::new(out, nw, nh).ok()?))
    } else {
        Some(Icon::from(RgbaIcon::new(rgba, width, height).ok()?))
    }
}

pub struct WindowHandle {
    shared: Arc<Shared>,
    proxy: EventLoopProxy,
    doc: Option<Handle>,
    thread: Option<JoinHandle<()>>,
}

impl WindowHandle {
    fn new(title: String, width: u32, height: u32) -> Result<Self, ()> {
        let shared = Arc::new(Shared {
            frame: Mutex::new(None),
            events: Mutex::new(VecDeque::new()),
            title: Mutex::new(Some(title)),
            icon: Mutex::new(None),
            closed: AtomicBool::new(false),
        });
        let app = WindowApp {
            width,
            height,
            shared: shared.clone(),
            window: None,
            surface: None,
            _context: None,
            cursor: (0.0, 0.0),
        };
        // winit 0.31 EventLoop is !Send: create and run it on the GUI thread.
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut builder = EventLoop::builder();
            // scriptc's runtime owns the main thread; allow the GUI thread on
            // Windows and X11 (both gate EventLoop::new on is_main_thread).
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            builder.with_any_thread(true);
            let Ok(event_loop) = builder.build() else {
                let _ = ready_tx.send(None);
                return;
            };
            let _ = ready_tx.send(Some(event_loop.create_proxy()));
            let _ = event_loop.run_app(Box::new(app));
        });
        let proxy = ready_rx.recv().map_err(|_| ())?.ok_or(())?;
        Ok(Self {
            shared,
            proxy,
            doc: None,
            thread: Some(thread),
        })
    }
}

thread_local! {
    static WINDOWS: RefCell<HashMap<Handle, WindowHandle>> = RefCell::new(HashMap::new());
}

pub(crate) fn window_open(title_ptr: *const u8, title_len: usize, width: u32, height: u32) -> Handle {
    let title = unsafe { in_str(title_ptr, title_len) }
        .map(str::to_string)
        .unwrap_or_else(|| "Blitz".to_string());
    let Ok(handle) = WindowHandle::new(title, width, height) else {
        return 0;
    };
    WINDOWS.with(|w| {
        let mut windows = w.borrow_mut();
        let id = next_doc_handle();
        windows.insert(id, handle);
        id
    })
}

pub(crate) fn window_set_title(window: Handle, title_ptr: *const u8, title_len: usize) -> i32 {
    let Some(title) = (unsafe { in_str(title_ptr, title_len) }) else {
        return ERR_INVALID_ARG;
    };
    WINDOWS.with(|w| {
        let mut windows = w.borrow_mut();
        let Some(win) = windows.get_mut(&window) else {
            return ERR_NOT_FOUND;
        };
        if win.shared.closed.load(Ordering::SeqCst) {
            return ERR_NOT_FOUND;
        }
        if let Ok(mut pending) = win.shared.title.lock() {
            *pending = Some(title.to_string());
        }
        win.proxy.wake_up();
        0
    })
}

pub(crate) fn window_set_icon(window: Handle, png_ptr: *const u8, png_len: usize) -> i32 {
    if png_ptr.is_null() || png_len == 0 {
        return ERR_INVALID_ARG;
    }
    let bytes = unsafe { std::slice::from_raw_parts(png_ptr, png_len) };
    const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
    let is_ico = bytes.len() >= 6 && bytes[2] == 1 && bytes[3] == 0;
    if !bytes.starts_with(PNG_MAGIC) && !is_ico {
        return ERR_INVALID_ARG;
    }
    WINDOWS.with(|w| {
        let mut windows = w.borrow_mut();
        let Some(win) = windows.get_mut(&window) else {
            return ERR_NOT_FOUND;
        };
        if win.shared.closed.load(Ordering::SeqCst) {
            return ERR_NOT_FOUND;
        }
        if let Ok(mut pending) = win.shared.icon.lock() {
            *pending = Some(bytes.to_vec());
        }
        win.proxy.wake_up();
        0
    })
}

pub(crate) fn window_present(window: Handle, doc: Handle) -> i32 {
    let Ok((width, height, rgba)) = crate::document::render_rgba(doc) else {
        return ERR_RENDER_FAILED;
    };
    WINDOWS.with(|w| {
        let mut windows = w.borrow_mut();
        let Some(win) = windows.get_mut(&window) else {
            return ERR_NOT_FOUND;
        };
        win.doc = Some(doc);
        if win.shared.closed.load(Ordering::SeqCst) {
            return ERR_NOT_FOUND;
        }
        if let Ok(mut frame) = win.shared.frame.lock() {
            *frame = Some(Frame {
                width,
                height,
                rgba,
            });
        }
        win.proxy.wake_up();
        0
    })
}

/// Drain OS events, forwarding pointer events to the attached document.
/// Returns 1 while the window is open, 0 once closed.
pub(crate) fn window_poll(window: Handle) -> i32 {
    let events: Vec<OsEvent> = WINDOWS.with(|w| {
        let mut windows = w.borrow_mut();
        let Some(win) = windows.get_mut(&window) else {
            return Vec::new();
        };
        win.shared
            .events
            .lock()
            .ok()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    });
    for event in events {
        if matches!(event, OsEvent::Close) {
            WINDOWS.with(|w| w.borrow_mut().remove(&window));
            return 0;
        }
        let doc = WINDOWS.with(|w| w.borrow().get(&window).and_then(|win| win.doc));
        let Some(doc) = doc else {
            continue;
        };
        match event {
            OsEvent::PointerMove { x, y } => {
                crate::document::blitz_document_dispatch_pointer(doc, 3, x, y, 0, 0);
            }
            OsEvent::PointerDown { x, y, button } => {
                crate::document::blitz_document_dispatch_pointer(doc, 1, x, y, button, 0);
            }
            OsEvent::PointerUp { x, y, button } => {
                crate::document::blitz_document_dispatch_pointer(doc, 2, x, y, button, 0);
            }
            OsEvent::Resize { width, height } => {
                crate::document::blitz_document_set_viewport(doc, width as f32, height as f32, 1.0);
            }
            OsEvent::Close => {}
        }
    }
    let open = WINDOWS.with(|w| {
        w.borrow()
            .get(&window)
            .is_some_and(|win| !win.shared.closed.load(Ordering::SeqCst))
    });
    if open { 1 } else { 0 }
}

pub(crate) fn window_close(window: Handle) {
    let Some(handle) = WINDOWS.with(|w| w.borrow_mut().remove(&window)) else {
        return;
    };
    handle.shared.closed.store(true, Ordering::SeqCst);
    handle.proxy.wake_up();
    if let Some(thread) = handle.thread {
        let _ = thread.join();
    }
}
