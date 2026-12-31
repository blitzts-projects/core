//! Canvas 2D rendering built directly on Blitz's own drawing stack:
//! `kurbo` paths + `peniko` brushes + `anyrender::recording::Scene`, rasterized
//! through `anyrender_vello_cpu::VelloCpuImageRenderer` into an RGBA8 bitmap
//! that is attached to a `<canvas>` DOM node as a replaced element.
//!
//! No separate 2D rasterizer dependency is introduced.

mod abi;
pub(crate) mod path;
mod text;

pub use abi::*;

use std::collections::HashMap;
use std::sync::Arc;

use anyrender::recording::Scene;
use anyrender::{AntiAliasing, ImageRenderer, PaintScene};
use kurbo::{Affine, BezPath, Cap, Join, Point, Rect, Shape, Stroke};
use peniko::{
    BlendMode, Brush, Color, Compose, Fill, Gradient, ImageAlphaType, ImageBrush, ImageData,
    ImageFormat, ImageSampler, Mix,
};

use crate::state::{Handle, with_state};

pub const MAX_CANVAS_DIM: u32 = 4096;

/// `(doc, node, width, height, rgba)` update published to a `<canvas>` DOM node.
pub type BitmapUpdate = (Handle, Handle, u32, u32, Arc<Vec<u8>>);

/// Source of a paint: a solid color, a gradient, or a repeating pattern.
#[derive(Clone, Copy, Debug)]
pub enum PaintSpec {
    Color(Color),
    Gradient(Handle),
    Pattern(Handle),
}

impl Default for PaintSpec {
    fn default() -> Self {
        Self::Color(Color::BLACK)
    }
}

impl PaintSpec {
    pub fn resolve(self, gradients: &HashMap<Handle, Gradient>, alpha: f32) -> Option<Brush> {
        match self {
            Self::Color(c) => Some(Brush::Solid(with_alpha(c, alpha))),
            Self::Gradient(h) => {
                let mut g = gradients.get(&h).cloned().unwrap_or_default();
                if alpha < 1.0 {
                    for stop in g.stops.iter_mut() {
                        stop.color.components[3] *= alpha.clamp(0.0, 1.0);
                    }
                }
                Some(Brush::Gradient(g))
            }
            Self::Pattern(_) => None,
        }
    }
}

/// RGBA8 tile and repetition/transform state backing a `CanvasPattern`.
#[derive(Clone)]
pub struct CanvasPatternData {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// 0 = repeat, 1 = repeat-x, 2 = repeat-y, 3 = no-repeat.
    pub repetition: u8,
    pub transform: Affine,
}

impl CanvasPatternData {
    pub fn is_visible(&self, ix: i32, iy: i32) -> bool {
        match self.repetition {
            1 => iy == 0,
            2 => ix == 0,
            3 => ix == 0 && iy == 0,
            _ => true,
        }
    }
}

fn with_alpha(mut color: Color, alpha: f32) -> Color {
    color.components[3] *= alpha.clamp(0.0, 1.0);
    color
}

/// Saved Canvas 2D state (a subset of the drawing state plus transform/clip).
#[derive(Clone)]
pub struct CanvasState {
    pub transform: Affine,
    pub fill: PaintSpec,
    pub stroke: PaintSpec,
    pub fill_pattern: Option<CanvasPatternData>,
    pub stroke_pattern: Option<CanvasPatternData>,
    pub global_alpha: f32,
    pub line_width: f64,
    pub line_cap: Cap,
    pub line_join: Join,
    pub miter_limit: f64,
    pub dash: Vec<f64>,
    pub dash_offset: f64,
    pub composite: u32,
    pub font_size: f32,
    pub font_family: String,
    pub font_weight: u16,
    pub font_italic: bool,
    pub text_align: u32,
    pub text_baseline: u32,
    pub image_smoothing: bool,
    pub shadow_blur: f64,
    pub shadow_color: Color,
    pub shadow_offset_x: f64,
    pub shadow_offset_y: f64,
    pub clip_layers: usize,
    pub has_layer: bool,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            transform: Affine::IDENTITY,
            fill: PaintSpec::Color(Color::BLACK),
            stroke: PaintSpec::Color(Color::BLACK),
            fill_pattern: None,
            stroke_pattern: None,
            global_alpha: 1.0,
            line_width: 1.0,
            line_cap: Cap::Butt,
            line_join: Join::Miter,
            miter_limit: 10.0,
            dash: Vec::new(),
            dash_offset: 0.0,
            composite: 0,
            font_size: 10.0,
            font_family: "sans-serif".into(),
            font_weight: 400,
            font_italic: false,
            text_align: 0,
            text_baseline: 0,
            image_smoothing: true,
            shadow_blur: 0.0,
            shadow_color: Color::TRANSPARENT,
            shadow_offset_x: 0.0,
            shadow_offset_y: 0.0,
            clip_layers: 0,
            has_layer: false,
        }
    }
}

impl CanvasState {
    pub fn stroke_style(&self) -> Stroke {
        Stroke {
            width: self.line_width,
            join: self.line_join,
            miter_limit: self.miter_limit,
            start_cap: self.line_cap,
            end_cap: self.line_cap,
            dash_pattern: kurbo::Dashes::from_slice(&self.dash),
            dash_offset: self.dash_offset,
        }
    }
}

/// A single `<canvas>` 2D drawing surface.
pub struct CanvasSurface {
    pub width: u32,
    pub height: u32,
    pub scene: Scene,
    pub path: BezPath,
    pub state: CanvasState,
    pub stack: Vec<CanvasState>,
    pub doc: Option<Handle>,
    pub node: Option<Handle>,
    pub dirty: bool,
    pub needs_publish: bool,
    pub rgba: Vec<u8>,
}

impl CanvasSurface {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.clamp(1, MAX_CANVAS_DIM);
        let h = height.clamp(1, MAX_CANVAS_DIM);
        Self {
            width: w,
            height: h,
            scene: Scene::new(),
            path: BezPath::new(),
            state: CanvasState::default(),
            stack: Vec::new(),
            doc: None,
            node: None,
            dirty: true,
            needs_publish: true,
            rgba: vec![0; (w as usize) * (h as usize) * 4],
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.clamp(1, MAX_CANVAS_DIM);
        let h = height.clamp(1, MAX_CANVAS_DIM);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        self.scene = Scene::new();
        self.path = BezPath::new();
        self.stack.clear();
        self.state = CanvasState::default();
        self.rgba = vec![0; (w as usize) * (h as usize) * 4];
        self.dirty = true;
        self.needs_publish = true;
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width as f64, self.height as f64)
    }

    fn begin_composite(&mut self) {
        if self.state.has_layer || self.state.composite == 0 {
            return;
        }
        let blend = composite_mode(self.state.composite);
        self.scene.push_layer(
            Fill::NonZero,
            blend,
            1.0,
            Affine::IDENTITY,
            &self.bounds(),
            None,
            None,
        );
        self.state.has_layer = true;
    }

    fn end_composite(&mut self) {
        if self.state.has_layer {
            self.scene.pop_layer();
            self.state.has_layer = false;
        }
    }

    pub fn save(&mut self) {
        self.stack.push(self.state.clone());
    }

    pub fn restore(&mut self) {
        let Some(prev) = self.stack.pop() else { return };
        while self.state.clip_layers > prev.clip_layers {
            self.scene.pop_layer();
            self.state.clip_layers -= 1;
        }
        if self.state.has_layer && !prev.has_layer {
            self.scene.pop_layer();
        } else if !self.state.has_layer && prev.has_layer {
            // Rare: composite changed while a layer was active.
            self.begin_composite();
        }
        self.state = prev;
        self.dirty = true;
    }

    pub fn fill_path(
        &mut self,
        path: &BezPath,
        fill_rule: Fill,
        gradients: &HashMap<Handle, Gradient>,
    ) {
        self.paint_shadow(path, fill_rule, false);
        self.begin_composite();
        if let PaintSpec::Pattern(_) = self.state.fill {
            if let Some(pattern) = self.state.fill_pattern.clone() {
                self.paint_pattern(path, fill_rule, false, &pattern);
            }
        } else if let Some(brush) = self.state.fill.resolve(gradients, self.state.global_alpha) {
            self.scene.fill(
                fill_rule,
                self.state.transform,
                peniko::BrushRef::from(&brush),
                None,
                path,
                AntiAliasing::Enabled,
            );
        }
        self.end_composite();
        self.dirty = true;
    }

    pub fn stroke_path(&mut self, path: &BezPath, gradients: &HashMap<Handle, Gradient>) {
        self.paint_shadow(path, Fill::NonZero, true);
        self.begin_composite();
        if let PaintSpec::Pattern(_) = self.state.stroke {
            if let Some(pattern) = self.state.stroke_pattern.clone() {
                self.paint_pattern(path, Fill::NonZero, true, &pattern);
            }
        } else if let Some(brush) = self
            .state
            .stroke
            .resolve(gradients, self.state.global_alpha)
        {
            self.scene.stroke(
                &self.state.stroke_style(),
                self.state.transform,
                peniko::BrushRef::from(&brush),
                None,
                path,
                AntiAliasing::Enabled,
            );
        }
        self.end_composite();
        self.dirty = true;
    }

    pub fn fill_rect(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        gradients: &HashMap<Handle, Gradient>,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rect = Rect::new(x, y, x + w, y + h);
        let mut path = BezPath::new();
        path.extend(rect.to_path(0.1));
        self.fill_path(&path, Fill::NonZero, gradients);
    }

    pub fn stroke_rect(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        gradients: &HashMap<Handle, Gradient>,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rect = Rect::new(x, y, x + w, y + h);
        let mut path = BezPath::new();
        path.extend(rect.to_path(0.1));
        self.stroke_path(&path, gradients);
    }

    /// Draw a drop shadow for `path`, offset in canvas space and blurred by
    /// a small multi-sample kernel (Vello CPU's multithreaded path drops
    /// layer filters, so blur is approximated by additive offsets).
    fn paint_shadow(&mut self, path: &BezPath, fill_rule: Fill, is_stroke: bool) {
        let s = &self.state;
        if s.shadow_color.components[3] <= 0.0
            || (s.shadow_offset_x == 0.0 && s.shadow_offset_y == 0.0 && s.shadow_blur <= 0.0)
        {
            return;
        }
        let r = s.shadow_blur * 0.5;
        let samples: [(f64, f64, f32); 9] = if r > 0.0 {
            [
                (0.0, 0.0, 0.35),
                (-r, 0.0, 0.12),
                (r, 0.0, 0.12),
                (0.0, -r, 0.12),
                (0.0, r, 0.12),
                (-r * 0.7, -r * 0.7, 0.08),
                (r * 0.7, -r * 0.7, 0.08),
                (-r * 0.7, r * 0.7, 0.08),
                (r * 0.7, r * 0.7, 0.08),
            ]
        } else {
            [
                (0.0, 0.0, 1.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
                (0.0, 0.0, 0.0),
            ]
        };
        let style = s.stroke_style();
        let base_transform = s.transform;
        for (bx, by, weight) in samples {
            if weight <= 0.0 {
                continue;
            }
            let color = with_alpha(s.shadow_color, s.global_alpha * weight);
            if color.components[3] <= 0.0 {
                continue;
            }
            let t = Affine::translate((s.shadow_offset_x + bx, s.shadow_offset_y + by))
                * base_transform;
            let brush = Brush::Solid(color);
            if is_stroke {
                self.scene.stroke(
                    &style,
                    t,
                    peniko::BrushRef::from(&brush),
                    None,
                    path,
                    AntiAliasing::Enabled,
                );
            } else {
                self.scene.fill(
                    fill_rule,
                    t,
                    peniko::BrushRef::from(&brush),
                    None,
                    path,
                    AntiAliasing::Enabled,
                );
            }
        }
    }

    /// Clip to `shape` and tile `pattern` through its transform.
    fn paint_pattern(
        &mut self,
        shape: &BezPath,
        fill_rule: Fill,
        is_stroke: bool,
        pattern: &CanvasPatternData,
    ) {
        let clip = if is_stroke {
            kurbo::stroke(
                shape.elements().iter().copied(),
                &self.state.stroke_style(),
                &kurbo::StrokeOpts::default(),
                0.1,
            )
        } else {
            shape.clone()
        };
        if clip.elements().is_empty() || pattern.width == 0 || pattern.height == 0 {
            return;
        }
        self.scene
            .push_clip_layer(fill_rule, self.state.transform, &clip);

        let mut brush = rgba_to_image_brush(&pattern.rgba, pattern.width, pattern.height);
        brush.sampler.alpha = self.state.global_alpha;
        if !self.state.image_smoothing {
            brush.sampler.quality = peniko::ImageQuality::Low;
        }

        let bounds = self.bounds();
        let inv = pattern.transform.inverse();
        if inv.as_coeffs().iter().all(|v| v.is_finite()) {
            let corners = [
                Point::new(bounds.x0, bounds.y0),
                Point::new(bounds.x1, bounds.y0),
                Point::new(bounds.x0, bounds.y1),
                Point::new(bounds.x1, bounds.y1),
            ];
            let mut minx = f64::INFINITY;
            let mut maxx = f64::NEG_INFINITY;
            let mut miny = f64::INFINITY;
            let mut maxy = f64::NEG_INFINITY;
            for c in corners {
                let p = inv * c;
                minx = minx.min(p.x);
                maxx = maxx.max(p.x);
                miny = miny.min(p.y);
                maxy = maxy.max(p.y);
            }
            let tw = pattern.width as f64;
            let th = pattern.height as f64;
            match pattern.repetition {
                1 => {
                    miny = miny.max(0.0);
                    maxy = maxy.min(th);
                }
                2 => {
                    minx = minx.max(0.0);
                    maxx = maxx.min(tw);
                }
                3 => {
                    minx = minx.max(0.0);
                    maxx = maxx.min(tw);
                    miny = miny.max(0.0);
                    maxy = maxy.min(th);
                }
                _ => {}
            }
            let ix0 = (minx / tw).floor() as i32;
            let ix1 = (maxx / tw).floor() as i32;
            let iy0 = (miny / th).floor() as i32;
            let iy1 = (maxy / th).floor() as i32;
            let mut count = 0usize;
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    if count >= 4096 {
                        break;
                    }
                    if !pattern.is_visible(ix, iy) {
                        continue;
                    }
                    let t = self.state.transform
                        * pattern.transform
                        * Affine::translate((ix as f64 * tw, iy as f64 * th));
                    self.scene.draw_image(brush.as_ref(), t);
                    count += 1;
                }
            }
        }
        self.scene.pop_layer();
    }

    pub fn clear_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rect = self
            .state
            .transform
            .transform_rect_bbox(Rect::new(x, y, x + w, y + h));
        self.scene.push_layer(
            Fill::NonZero,
            BlendMode::new(Mix::Normal, Compose::Clear),
            1.0,
            Affine::IDENTITY,
            &rect,
            None,
            None,
        );
        self.scene.pop_layer();
        self.dirty = true;
    }

    pub fn clip(&mut self, fill_rule: Fill) {
        let transform = self.state.transform;
        let path = std::mem::take(&mut self.path);
        self.scene.push_clip_layer(fill_rule, transform, &path);
        self.path = path;
        self.state.clip_layers += 1;
        self.dirty = true;
    }

    /// Rasterize the recorded scene into `self.rgba`.
    pub fn rasterize(&mut self) {
        if !cfg!(feature = "cpu-render") {
            return;
        }
        let mut renderer = anyrender_vello_cpu::VelloCpuImageRenderer::new(self.width, self.height);
        renderer.render(
            |scene| scene.append_scene(self.scene.clone(), Affine::IDENTITY),
            &mut self.rgba,
        );
        self.dirty = false;
        self.needs_publish = true;
    }

    /// Rasterize (if needed) and return the bitmap to publish to the DOM node.
    pub fn flush(&mut self) -> Option<BitmapUpdate> {
        if !self.dirty && !self.needs_publish {
            return None;
        }
        self.rasterize();
        let update = (
            self.doc?,
            self.node?,
            self.width,
            self.height,
            Arc::new(self.rgba.clone()),
        );
        self.needs_publish = false;
        Some(update)
    }
}

fn publish_bitmaps(updates: Vec<BitmapUpdate>) {
    if updates.is_empty() {
        return;
    }
    with_state(|s| {
        for (doc, node, w, h, data) in updates {
            let Some(ds) = crate::document::find_doc(s, doc) else {
                continue;
            };
            let Some(id) = ds.id(node) else {
                continue;
            };
            let mut mutr = ds.doc.mutate();
            mutr.set_canvas_bitmap(id, w, h, data);
            mutr.flush();
        }
    });
}

/// Map Canvas 2D `globalCompositeOperation` indices to peniko blend modes.
fn composite_mode(op: u32) -> BlendMode {
    let mix = match op {
        3 => Mix::Multiply,
        4 => Mix::Screen,
        5 => Mix::Overlay,
        6 => Mix::Darken,
        7 => Mix::Lighten,
        8 => Mix::ColorDodge,
        9 => Mix::ColorBurn,
        10 => Mix::HardLight,
        11 => Mix::SoftLight,
        12 => Mix::Difference,
        13 => Mix::Exclusion,
        14 => Mix::Hue,
        15 => Mix::Saturation,
        16 => Mix::Color,
        17 => Mix::Luminosity,
        _ => Mix::Normal,
    };
    let compose = match op {
        1 => Compose::Copy,
        2 => Compose::DestOver,
        _ => Compose::SrcOver,
    };
    BlendMode::new(mix, compose)
}

pub(crate) fn with_canvas<R>(
    handle: Handle,
    f: impl FnOnce(&mut CanvasSurface, &HashMap<Handle, Gradient>) -> R,
) -> Option<R> {
    with_state(|s| {
        let surface = s.canvases.get_mut(&handle)?;
        let gradients = &s.gradients;
        Some(f(surface, gradients))
    })
}

pub(crate) fn with_canvas_paths<R>(
    handle: Handle,
    f: impl FnOnce(&mut CanvasSurface, &HashMap<Handle, Gradient>, &HashMap<Handle, BezPath>) -> R,
) -> Option<R> {
    with_state(|s| {
        let surface = s.canvases.get_mut(&handle)?;
        Some(f(surface, &s.gradients, &s.paths))
    })
}

pub(crate) fn with_path<R>(handle: Handle, f: impl FnOnce(&mut BezPath) -> R) -> Option<R> {
    with_state(|s| {
        let p = s.paths.get_mut(&handle)?;
        Some(f(p))
    })
}

/// Rasterize and publish every dirty canvas before a render/resolve pass.
pub(crate) fn flush_all_canvases() {
    let handles: Vec<Handle> = with_state(|s| {
        s.canvases
            .iter()
            .filter(|(_, c)| c.dirty || c.needs_publish)
            .map(|(h, _)| *h)
            .collect()
    });
    let mut updates = Vec::new();
    for h in handles {
        if let Some(update) = with_canvas(h, |c, _| c.flush()).flatten() {
            updates.push(update);
        }
    }
    publish_bitmaps(updates);
}

pub(crate) fn rgba_to_image_brush(rgba: &[u8], width: u32, height: u32) -> ImageBrush {
    ImageBrush {
        image: ImageData {
            data: peniko::Blob::new(Arc::new(rgba.to_vec())),
            format: ImageFormat::Rgba8,
            width,
            height,
            alpha_type: ImageAlphaType::Alpha,
        },
        sampler: ImageSampler::default(),
    }
}

pub(crate) fn point_in_path(path: &BezPath, x: f64, y: f64, rule: u32) -> bool {
    path::contains(path, x, y, rule)
}
