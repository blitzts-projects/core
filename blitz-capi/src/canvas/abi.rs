//! C ABI exports for the Canvas 2D API.
//!
//! Every function here is registered in [`crate::abi::BINDINGS`] so that
//! `blitz.h`, `blitz.d.ts` and `ffi.json` are generated from one source of truth.

use anyrender::PaintScene;
use kurbo::{Affine, BezPath, Cap, Join, Point, Shape};
use peniko::{Color, Fill, Gradient};

use super::path as path_util;
use super::text::{draw_text, measure_text, parse_font};
use super::{
    CanvasSurface, MAX_CANVAS_DIM, point_in_path, rgba_to_image_brush, with_canvas,
    with_canvas_paths, with_path,
};
use crate::c_fn;
use crate::state::{ERR_BUFFER_TOO_SMALL, ERR_NOT_FOUND, Handle, State, with_state, write_bytes};

fn parse_f64_list(s: &str) -> Vec<f64> {
    s.split(',')
        .filter_map(|p| p.trim().parse::<f64>().ok())
        .collect()
}

fn color(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::from_rgba8(
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn fill_rule(rule: u32) -> Fill {
    if rule == 1 {
        Fill::EvenOdd
    } else {
        Fill::NonZero
    }
}

// ---------------------------------------------------------------------------
// Surface lifecycle
// ---------------------------------------------------------------------------

c_fn! {
    /// Create a Canvas 2D surface of `width` x `height` pixels.
    blitz_canvas_create(width: u32, height: u32) -> Handle {
        with_state(|s| {
            s.next_canvas = s.next_canvas.wrapping_add(1).max(1);
            let handle = s.next_canvas;
            s.canvases.insert(handle, CanvasSurface::new(width, height));
            handle
        })
    }
}

c_fn! {
    /// Destroy a Canvas 2D surface.
    blitz_canvas_destroy(canvas: Handle) -> () {
        with_state(|s| { s.canvases.remove(&canvas); });
    }
}

c_fn! {
    /// Return the canvas width attribute.
    blitz_canvas_get_width(canvas: Handle) -> u32 {
        with_canvas(canvas, |c, _| c.width).unwrap_or(0)
    }
}

c_fn! {
    /// Return the canvas height attribute.
    blitz_canvas_get_height(canvas: Handle) -> u32 {
        with_canvas(canvas, |c, _| c.height).unwrap_or(0)
    }
}

c_fn! {
    /// Set the canvas width attribute (clears the canvas, per HTML spec).
    blitz_canvas_set_width(canvas: Handle, width: u32) -> () {
        with_canvas(canvas, |c, _| {
            let h = c.height;
            c.resize(width.clamp(1, MAX_CANVAS_DIM), h);
        });
    }
}

c_fn! {
    /// Set the canvas height attribute (clears the canvas, per HTML spec).
    blitz_canvas_set_height(canvas: Handle, height: u32) -> () {
        with_canvas(canvas, |c, _| {
            let w = c.width;
            c.resize(w, height.clamp(1, MAX_CANVAS_DIM));
        });
    }
}

c_fn! {
    /// Resize the canvas (clears the canvas, per HTML spec).
    blitz_canvas_resize(canvas: Handle, width: u32, height: u32) -> () {
        with_canvas(canvas, |c, _| c.resize(width, height));
    }
}

c_fn! {
    /// Bind this canvas surface to a `<canvas>` DOM node.
    blitz_canvas_attach(canvas: Handle, doc: Handle, node: Handle) -> () {
        with_canvas(canvas, |c, _| {
            c.doc = Some(doc);
            c.node = Some(node);
        });
    }
}

c_fn! {
    /// Rasterize and publish the canvas bitmap to its DOM node.
    blitz_canvas_flush(canvas: Handle) -> i32 {
        let update = with_canvas(canvas, |c, _| c.flush()).flatten();
        match update {
            Some(u) => {
                super::publish_bitmaps(vec![u]);
                0
            }
            None => ERR_NOT_FOUND,
        }
    }
}

c_fn! {
    /// Read the whole canvas as RGBA8 pixels into `out`.
    blitz_canvas_get_pixels(canvas: Handle, out: *mut u8, cap: usize) -> i32 {
        with_canvas(canvas, |c, _| {
            c.rasterize();
            write_bytes(&c.rgba, out, cap)
        }).unwrap_or(ERR_NOT_FOUND)
    }
}

// ---------------------------------------------------------------------------
// Drawing state
// ---------------------------------------------------------------------------

c_fn! {
    /// Save the current canvas drawing state.
    blitz_canvas_save(canvas: Handle) -> () {
        with_canvas(canvas, |c, _| c.save());
    }
}

c_fn! {
    /// Restore the last saved canvas drawing state.
    blitz_canvas_restore(canvas: Handle) -> () {
        with_canvas(canvas, |c, _| c.restore());
    }
}

c_fn! {
    /// Reset all canvas drawing state to defaults.
    blitz_canvas_reset(canvas: Handle) -> () {
        with_canvas(canvas, |c, _| {
            c.stack.clear();
            c.state = Default::default();
        });
    }
}

c_fn! {
    /// Set fill style to a solid RGBA color (components in 0..1).
    blitz_canvas_set_fill_color(canvas: Handle, r: f32, g: f32, b: f32, a: f32) -> () {
        with_canvas(canvas, |c, _| {
            c.state.fill = super::PaintSpec::Color(color(r, g, b, a));
            c.state.fill_pattern = None;
        });
    }
}

c_fn! {
    /// Set fill style to a gradient handle.
    blitz_canvas_set_fill_gradient(canvas: Handle, gradient: Handle) -> () {
        with_canvas(canvas, |c, _| {
            c.state.fill = super::PaintSpec::Gradient(gradient);
            c.state.fill_pattern = None;
        });
    }
}

c_fn! {
    /// Set fill style to a pattern handle.
    blitz_canvas_set_fill_pattern(canvas: Handle, pattern: Handle) -> () {
        let data = with_state(|s| s.patterns.get(&pattern).cloned());
        with_canvas(canvas, |c, _| {
            c.state.fill = super::PaintSpec::Pattern(pattern);
            c.state.fill_pattern = data;
        });
    }
}

c_fn! {
    /// Set stroke style to a solid RGBA color (components in 0..1).
    blitz_canvas_set_stroke_color(canvas: Handle, r: f32, g: f32, b: f32, a: f32) -> () {
        with_canvas(canvas, |c, _| {
            c.state.stroke = super::PaintSpec::Color(color(r, g, b, a));
            c.state.stroke_pattern = None;
        });
    }
}

c_fn! {
    /// Set stroke style to a gradient handle.
    blitz_canvas_set_stroke_gradient(canvas: Handle, gradient: Handle) -> () {
        with_canvas(canvas, |c, _| {
            c.state.stroke = super::PaintSpec::Gradient(gradient);
            c.state.stroke_pattern = None;
        });
    }
}

c_fn! {
    /// Set stroke style to a pattern handle.
    blitz_canvas_set_stroke_pattern(canvas: Handle, pattern: Handle) -> () {
        let data = with_state(|s| s.patterns.get(&pattern).cloned());
        with_canvas(canvas, |c, _| {
            c.state.stroke = super::PaintSpec::Pattern(pattern);
            c.state.stroke_pattern = data;
        });
    }
}

c_fn! {
    /// Set global alpha multiplier (0..1).
    blitz_canvas_set_global_alpha(canvas: Handle, alpha: f32) -> () {
        with_canvas(canvas, |c, _| c.state.global_alpha = alpha.clamp(0.0, 1.0));
    }
}

c_fn! {
    /// Set `globalCompositeOperation` by index (0 = source-over).
    blitz_canvas_set_composite_op(canvas: Handle, op: u32) -> () {
        with_canvas(canvas, |c, _| c.state.composite = op);
    }
}

c_fn! {
    /// Set line width.
    blitz_canvas_set_line_width(canvas: Handle, width: f64) -> () {
        with_canvas(canvas, |c, _| c.state.line_width = width.max(0.0));
    }
}

c_fn! {
    /// Set `lineCap` (0 butt, 1 round, 2 square).
    blitz_canvas_set_line_cap(canvas: Handle, cap: u32) -> () {
        with_canvas(canvas, |c, _| {
            c.state.line_cap = match cap { 1 => Cap::Round, 2 => Cap::Square, _ => Cap::Butt };
        });
    }
}

c_fn! {
    /// Set `lineJoin` (0 miter, 1 round, 2 bevel).
    blitz_canvas_set_line_join(canvas: Handle, join: u32) -> () {
        with_canvas(canvas, |c, _| {
            c.state.line_join = match join { 1 => Join::Round, 2 => Join::Bevel, _ => Join::Miter };
        });
    }
}

c_fn! {
    /// Set `miterLimit`.
    blitz_canvas_set_miter_limit(canvas: Handle, limit: f64) -> () {
        with_canvas(canvas, |c, _| c.state.miter_limit = limit.max(0.0));
    }
}

c_fn! {
    /// Set `setLineDash` pattern as comma-separated lengths.
    blitz_canvas_set_line_dash(canvas: Handle, dash_ptr: *const u8, dash_len: usize) -> () {
        let dash = unsafe { crate::state::in_str(dash_ptr, dash_len) }
            .map(parse_f64_list).unwrap_or_default();
        with_canvas(canvas, |c, _| c.state.dash = dash);
    }
}

c_fn! {
    /// Set `lineDashOffset`.
    blitz_canvas_set_line_dash_offset(canvas: Handle, offset: f64) -> () {
        with_canvas(canvas, |c, _| c.state.dash_offset = offset);
    }
}

c_fn! {
    /// Set `shadowBlur`.
    blitz_canvas_set_shadow_blur(canvas: Handle, blur: f64) -> () {
        with_canvas(canvas, |c, _| c.state.shadow_blur = blur.max(0.0));
    }
}

c_fn! {
    /// Set `shadowColor` (RGBA components in 0..1).
    blitz_canvas_set_shadow_color(canvas: Handle, r: f32, g: f32, b: f32, a: f32) -> () {
        with_canvas(canvas, |c, _| c.state.shadow_color = color(r, g, b, a));
    }
}

c_fn! {
    /// Set `shadowOffsetX`.
    blitz_canvas_set_shadow_offset_x(canvas: Handle, x: f64) -> () {
        with_canvas(canvas, |c, _| c.state.shadow_offset_x = x);
    }
}

c_fn! {
    /// Set `shadowOffsetY`.
    blitz_canvas_set_shadow_offset_y(canvas: Handle, y: f64) -> () {
        with_canvas(canvas, |c, _| c.state.shadow_offset_y = y);
    }
}

c_fn! {
    /// Set the CSS `font` shorthand.
    blitz_canvas_set_font(canvas: Handle, font_ptr: *const u8, font_len: usize) -> () {
        let Some(font) = (unsafe { crate::state::in_str(font_ptr, font_len) }) else { return };
        let (size, weight, italic, family) = parse_font(font);
        with_canvas(canvas, |c, _| {
            c.state.font_size = size;
            c.state.font_weight = weight;
            c.state.font_family = family;
            c.state.font_italic = italic;
        });
    }
}

c_fn! {
    /// Set `textAlign` (0 start, 1 end, 2 center, 3 left, 4 right).
    blitz_canvas_set_text_align(canvas: Handle, align: u32) -> () {
        with_canvas(canvas, |c, _| c.state.text_align = align);
    }
}

c_fn! {
    /// Set `textBaseline` (0 alphabetic, 1 top, 2 middle, 3 bottom, 4 hanging, 5 ideographic).
    blitz_canvas_set_text_baseline(canvas: Handle, baseline: u32) -> () {
        with_canvas(canvas, |c, _| c.state.text_baseline = baseline);
    }
}

c_fn! {
    /// Set `imageSmoothingEnabled`.
    blitz_canvas_set_image_smoothing_enabled(canvas: Handle, enabled: bool) -> () {
        with_canvas(canvas, |c, _| c.state.image_smoothing = enabled);
    }
}

// ---------------------------------------------------------------------------
// Transforms
// ---------------------------------------------------------------------------

c_fn! {
    /// Multiply the current transform by a translation.
    blitz_canvas_translate(canvas: Handle, tx: f64, ty: f64) -> () {
        with_canvas(canvas, |c, _| c.state.transform *= Affine::translate((tx, ty)));
    }
}

c_fn! {
    /// Multiply the current transform by a rotation (radians).
    blitz_canvas_rotate(canvas: Handle, angle: f64) -> () {
        with_canvas(canvas, |c, _| c.state.transform *= Affine::rotate(angle));
    }
}

c_fn! {
    /// Multiply the current transform by a scale.
    blitz_canvas_scale(canvas: Handle, sx: f64, sy: f64) -> () {
        with_canvas(canvas, |c, _| c.state.transform *= Affine::scale_non_uniform(sx, sy));
    }
}

c_fn! {
    /// Multiply the current transform by the matrix (a, b, c, d, e, f).
    blitz_canvas_transform(canvas: Handle, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> () {
        with_canvas(canvas, |s, _| s.state.transform *= Affine::new([a, b, c, d, e, f]));
    }
}

c_fn! {
    /// Replace the current transform with the matrix (a, b, c, d, e, f).
    blitz_canvas_set_transform(canvas: Handle, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> () {
        with_canvas(canvas, |s, _| s.state.transform = Affine::new([a, b, c, d, e, f]));
    }
}

c_fn! {
    /// Reset the current transform to identity.
    blitz_canvas_reset_transform(canvas: Handle) -> () {
        with_canvas(canvas, |s, _| s.state.transform = Affine::IDENTITY);
    }
}

c_fn! {
    /// Write the current transform as 6 f64 values (a, b, c, d, e, f) into `out`.
    blitz_canvas_get_transform(canvas: Handle, out: *mut u8, cap: usize) -> i32 {
        with_canvas(canvas, |s, _| {
            let m = s.state.transform.as_coeffs();
            write_bytes(bytemuck::cast_slice(&m), out, cap)
        }).unwrap_or(ERR_NOT_FOUND)
    }
}

// ---------------------------------------------------------------------------
// Gradients
// ---------------------------------------------------------------------------

c_fn! {
    /// Create a linear gradient from (x0, y0) to (x1, y1).
    blitz_canvas_create_linear_gradient(x0: f64, y0: f64, x1: f64, y1: f64) -> Handle {
        with_state(|s| {
            s.next_gradient = s.next_gradient.wrapping_add(1).max(1);
            let h = s.next_gradient;
            s.gradients.insert(h, Gradient::new_linear((x0 as f32, y0 as f32), (x1 as f32, y1 as f32)));
            h
        })
    }
}

c_fn! {
    /// Create a radial gradient between two circles.
    blitz_canvas_create_radial_gradient(x0: f64, y0: f64, r0: f64, x1: f64, y1: f64, r1: f64) -> Handle {
        with_state(|s| {
            s.next_gradient = s.next_gradient.wrapping_add(1).max(1);
            let h = s.next_gradient;
            s.gradients.insert(
                h,
                Gradient::new_two_point_radial(
                    (x0 as f32, y0 as f32), r0.max(0.0) as f32,
                    (x1 as f32, y1 as f32), r1.max(0.0) as f32,
                ),
            );
            h
        })
    }
}

c_fn! {
    /// Create a conic (sweep) gradient centered at (x, y), angles in radians.
    blitz_canvas_create_conic_gradient(x: f64, y: f64, start: f64, end: f64) -> Handle {
        with_state(|s| {
            s.next_gradient = s.next_gradient.wrapping_add(1).max(1);
            let h = s.next_gradient;
            s.gradients.insert(h, Gradient::new_sweep((x as f32, y as f32), start as f32, end as f32));
            h
        })
    }
}

c_fn! {
    /// Add a color stop (offset 0..1, RGBA components 0..1) to a gradient.
    blitz_canvas_gradient_add_color_stop(gradient: Handle, offset: f32, r: f32, g: f32, b: f32, a: f32) -> () {
        with_state(|s| {
            if let Some(grad) = s.gradients.get_mut(&gradient) {
                grad.stops.push(peniko::ColorStop {
                    offset: offset.clamp(0.0, 1.0),
                    color: color(r, g, b, a).into(),
                });
            }
        });
    }
}

c_fn! {
    /// Destroy a gradient handle.
    blitz_canvas_gradient_destroy(gradient: Handle) -> () {
        with_state(|s| { s.gradients.remove(&gradient); });
    }
}

c_fn! {
    /// Create a CanvasPattern from `src` canvas and a repetition string.
    blitz_canvas_pattern_create(src: Handle, rep_ptr: *const u8, rep_len: usize) -> Handle {
        let rep = unsafe { crate::state::in_str(rep_ptr, rep_len) }.unwrap_or("repeat");
        let repetition = match rep {
            "repeat-x" => 1,
            "repeat-y" => 2,
            "no-repeat" => 3,
            _ => 0,
        };
        let data = with_canvas(src, |c, _| {
            if c.dirty {
                c.rasterize();
            }
            super::CanvasPatternData {
                rgba: c.rgba.clone(),
                width: c.width,
                height: c.height,
                repetition,
                transform: Affine::IDENTITY,
            }
        });
        let Some(data) = data else { return 0 };
        with_state(|s| {
            s.next_pattern = s.next_pattern.wrapping_add(1).max(1);
            let h = s.next_pattern;
            s.patterns.insert(h, data);
            h
        })
    }
}

c_fn! {
    /// Destroy a CanvasPattern handle.
    blitz_canvas_pattern_destroy(pattern: Handle) -> () {
        with_state(|s| { s.patterns.remove(&pattern); });
    }
}

c_fn! {
    /// Set the DOMMatrix transform (a..f) of a CanvasPattern.
    blitz_canvas_pattern_set_transform(pattern: Handle, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) -> () {
        let t = Affine::new([a, b, c, d, e, f]);
        with_state(|s| {
            if let Some(p) = s.patterns.get_mut(&pattern) {
                p.transform = t;
            }
            for canvas in s.canvases.values_mut() {
                if let (true, Some(p)) = (
                    matches!(canvas.state.fill, super::PaintSpec::Pattern(h) if h == pattern),
                    canvas.state.fill_pattern.as_mut(),
                ) {
                    p.transform = t;
                }
                if let (true, Some(p)) = (
                    matches!(canvas.state.stroke, super::PaintSpec::Pattern(h) if h == pattern),
                    canvas.state.stroke_pattern.as_mut(),
                ) {
                    p.transform = t;
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Rectangles
// ---------------------------------------------------------------------------

c_fn! {
    /// Clear the given rectangle to transparent black.
    blitz_canvas_clear_rect(canvas: Handle, x: f64, y: f64, w: f64, h: f64) -> () {
        with_canvas(canvas, |c, _| c.clear_rect(x, y, w, h));
    }
}

c_fn! {
    /// Fill the given rectangle with the current fill style.
    blitz_canvas_fill_rect(canvas: Handle, x: f64, y: f64, w: f64, h: f64) -> () {
        with_canvas(canvas, |c, s| c.fill_rect(x, y, w, h, s));
    }
}

c_fn! {
    /// Stroke the given rectangle with the current stroke style.
    blitz_canvas_stroke_rect(canvas: Handle, x: f64, y: f64, w: f64, h: f64) -> () {
        with_canvas(canvas, |c, s| c.stroke_rect(x, y, w, h, s));
    }
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

c_fn! {
    /// Start a new subpath.
    blitz_canvas_begin_path(canvas: Handle) -> () {
        with_canvas(canvas, |c, _| c.path = BezPath::new());
    }
}

c_fn! {
    /// Close the current subpath.
    blitz_canvas_close_path(canvas: Handle) -> () {
        with_canvas(canvas, |c, _| c.path.close_path());
    }
}

c_fn! {
    /// Move the pen to (x, y).
    blitz_canvas_move_to(canvas: Handle, x: f64, y: f64) -> () {
        with_canvas(canvas, |c, _| c.path.move_to((x, y)));
    }
}

c_fn! {
    /// Append a line to (x, y).
    blitz_canvas_line_to(canvas: Handle, x: f64, y: f64) -> () {
        with_canvas(canvas, |c, _| c.path.line_to((x, y)));
    }
}

c_fn! {
    /// Append a cubic Bezier curve.
    blitz_canvas_bezier_curve_to(canvas: Handle, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) -> () {
        with_canvas(canvas, |c, _| c.path.curve_to((c1x, c1y), (c2x, c2y), (x, y)));
    }
}

c_fn! {
    /// Append a quadratic Bezier curve.
    blitz_canvas_quadratic_curve_to(canvas: Handle, cx: f64, cy: f64, x: f64, y: f64) -> () {
        with_canvas(canvas, |c, _| c.path.quad_to((cx, cy), (x, y)));
    }
}

c_fn! {
    /// Append a circular arc centered at (x, y), angles in radians.
    blitz_canvas_arc(canvas: Handle, x: f64, y: f64, r: f64, start: f64, end: f64, ccw: bool) -> () {
        with_canvas(canvas, |c, _| path_util::arc(&mut c.path, x, y, r, start, end, ccw));
    }
}

c_fn! {
    /// Append an arc tangent to the current point and the line to (x2, y2).
    blitz_canvas_arc_to(canvas: Handle, x1: f64, y1: f64, x2: f64, y2: f64, r: f64) -> () {
        with_canvas(canvas, |c, _| path_util::arc_to(&mut c.path, x1, y1, x2, y2, r));
    }
}

c_fn! {
    /// Append an elliptical arc.
    blitz_canvas_ellipse(canvas: Handle, x: f64, y: f64, rx: f64, ry: f64, rotation: f64, start: f64, end: f64, ccw: bool) -> () {
        with_canvas(canvas, |c, _| path_util::ellipse(&mut c.path, x, y, rx, ry, rotation, start, end, ccw));
    }
}

c_fn! {
    /// Append a closed rectangle subpath.
    blitz_canvas_rect(canvas: Handle, x: f64, y: f64, w: f64, h: f64) -> () {
        with_canvas(canvas, |c, _| path_util::rect(&mut c.path, x, y, w, h));
    }
}

c_fn! {
    /// Append a rounded rectangle; `radii` is a comma-separated list of 1..=4 corner radii.
    blitz_canvas_round_rect(canvas: Handle, x: f64, y: f64, w: f64, h: f64, radii_ptr: *const u8, radii_len: usize) -> () {
        let radii = unsafe { crate::state::in_str(radii_ptr, radii_len) }
            .map(parse_f64_list).unwrap_or_default();
        with_canvas(canvas, |c, _| path_util::round_rect(&mut c.path, x, y, w, h, &radii));
    }
}

c_fn! {
    /// Fill the current path with the active fill style (rule: 0 nonzero, 1 evenodd).
    blitz_canvas_fill(canvas: Handle, rule: u32) -> () {
        with_canvas(canvas, |c, s| {
            let path = c.path.clone();
            c.fill_path(&path, fill_rule(rule), s);
        });
    }
}

c_fn! {
    /// Stroke the current path with the active stroke style.
    blitz_canvas_stroke(canvas: Handle) -> () {
        with_canvas(canvas, |c, s| {
            let path = c.path.clone();
            c.stroke_path(&path, s);
        });
    }
}

c_fn! {
    /// Clip subsequent drawing to the current path (rule: 0 nonzero, 1 evenodd).
    blitz_canvas_clip(canvas: Handle, rule: u32) -> () {
        with_canvas(canvas, |c, _| c.clip(fill_rule(rule)));
    }
}

c_fn! {
    /// Test whether (x, y) lies inside the current path in canvas space.
    blitz_canvas_is_point_in_path(canvas: Handle, x: f64, y: f64, rule: u32) -> bool {
        with_canvas(canvas, |c, _| {
            let inv = c.state.transform.inverse();
            let p = inv * Point::new(x, y);
            point_in_path(&c.path, p.x, p.y, rule)
        }).unwrap_or(false)
    }
}

c_fn! {
    /// Test whether (x, y) lies within the stroked outline of the current path.
    blitz_canvas_is_point_in_stroke(canvas: Handle, x: f64, y: f64) -> bool {
        with_canvas(canvas, |c, _| {
            let inv = c.state.transform.inverse();
            let p = inv * Point::new(x, y);
            stroke_contains(&c.path, &c.state.stroke_style(), p)
        }).unwrap_or(false)
    }
}

fn stroke_contains(path: &BezPath, stroke: &kurbo::Stroke, p: Point) -> bool {
    let outline = kurbo::stroke(
        path.elements().iter().copied(),
        stroke,
        &kurbo::StrokeOpts::default(),
        0.1,
    );
    outline.contains(p)
}

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

c_fn! {
    /// Fill `text` at (x, y); `max_width < 0` means no horizontal scaling.
    blitz_canvas_fill_text(canvas: Handle, text_ptr: *const u8, text_len: usize, x: f64, y: f64, max_width: f64) -> () {
        let Some(text) = (unsafe { crate::state::in_str(text_ptr, text_len) }) else { return };
        with_canvas(canvas, |c, s| {
            draw_text(c, text, x, y, (max_width >= 0.0).then_some(max_width), false, s);
        });
    }
}

c_fn! {
    /// Stroke `text` at (x, y); `max_width < 0` means no horizontal scaling.
    blitz_canvas_stroke_text(canvas: Handle, text_ptr: *const u8, text_len: usize, x: f64, y: f64, max_width: f64) -> () {
        let Some(text) = (unsafe { crate::state::in_str(text_ptr, text_len) }) else { return };
        with_canvas(canvas, |c, s| {
            draw_text(c, text, x, y, (max_width >= 0.0).then_some(max_width), true, s);
        });
    }
}

c_fn! {
    /// Measure `text`, writing 5 f32 metrics into `out`.
    blitz_canvas_measure_text(canvas: Handle, text_ptr: *const u8, text_len: usize, out: *mut u8, cap: usize) -> i32 {
        let Some(text) = (unsafe { crate::state::in_str(text_ptr, text_len) }) else {
            return ERR_NOT_FOUND;
        };
        with_canvas(canvas, |c, _| {
            if out.is_null() || cap < 20 { return ERR_BUFFER_TOO_SMALL; }
            let buf = unsafe { crate::state::out_slice(out, 20) };
            measure_text(text, &c.state, buf)
        }).unwrap_or(ERR_NOT_FOUND)
    }
}

// ---------------------------------------------------------------------------
// Images and pixel data
// ---------------------------------------------------------------------------

c_fn! {
    /// Draw `src` canvas (or a sub-rectangle of it) into this canvas.
    blitz_canvas_draw_image(
        canvas: Handle, src: Handle,
        sx: f64, sy: f64, sw: f64, sh: f64,
        dx: f64, dy: f64, dw: f64, dh: f64,
    ) -> () {
        let src_data = with_canvas(src, |c, _| {
            if c.dirty {
                c.rasterize();
            }
            (c.rgba.clone(), c.width, c.height)
        });
        let Some((rgba, sw_px, sh_px)) = src_data else { return };
        with_canvas(canvas, |c, _| {
            if sw <= 0.0 || sh <= 0.0 || dw <= 0.0 || dh <= 0.0 {
                return;
            }
            // Vello maps the whole image brush through the supplied transform,
            // so clip the source sub-rectangle out of the RGBA buffer first.
            let x0 = sx.floor().max(0.0) as u32;
            let y0 = sy.floor().max(0.0) as u32;
            let x1 = (sx + sw).ceil().min(sw_px as f64) as u32;
            let y1 = (sy + sh).ceil().min(sh_px as f64) as u32;
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            let (cw, ch) = (x1 - x0, y1 - y0);
            let mut cropped = Vec::with_capacity((cw as usize) * (ch as usize) * 4);
            for y in y0..y1 {
                let start = ((y as usize) * (sw_px as usize) + (x0 as usize)) * 4;
                let end = start + (cw as usize) * 4;
                if let Some(row) = rgba.get(start..end) {
                    cropped.extend_from_slice(row);
                } else {
                    cropped.resize(cropped.len() + (cw as usize) * 4, 0);
                }
            }
            let scale_x = dw / sw;
            let scale_y = dh / sh;
            let ox = dx + (x0 as f64 - sx) * scale_x;
            let oy = dy + (y0 as f64 - sy) * scale_y;
            let mut brush = rgba_to_image_brush(&cropped, cw, ch);
            if !c.state.image_smoothing {
                brush.sampler.quality = peniko::ImageQuality::Low;
            }
            let t = c.state.transform
                * Affine::translate((ox, oy))
                * Affine::scale_non_uniform(scale_x, scale_y);
            c.begin_composite();
            c.scene.draw_image(brush.as_ref(), t);
            c.end_composite();
            c.dirty = true;
        });
    }
}

c_fn! {
    /// Read a rectangle of RGBA8 pixels from the canvas (straight alpha).
    blitz_canvas_get_image_data(canvas: Handle, x: i32, y: i32, w: i32, h: i32, out: *mut u8, cap: usize) -> i32 {
        with_canvas(canvas, |c, _| {
            c.rasterize();
            if w <= 0 || h <= 0 { return 0; }
            let (cw, ch) = (c.width as i32, c.height as i32);
            let mut result = vec![0u8; (w as usize) * (h as usize) * 4];
            for py in 0..h {
                let sy = y + py;
                if sy < 0 || sy >= ch { continue; }
                for px in 0..w {
                    let sx = x + px;
                    if sx < 0 || sx >= cw { continue; }
                    let si = ((sy as usize) * (cw as usize) + sx as usize) * 4;
                    let di = ((py as usize) * (w as usize) + px as usize) * 4;
                    result[di..di + 4].copy_from_slice(&c.rgba[si..si + 4]);
                }
            }
            write_bytes(&result, out, cap)
        }).unwrap_or(ERR_NOT_FOUND)
    }
}

c_fn! {
    /// Write RGBA8 pixels into the canvas at (x, y), replacing destination pixels.
    blitz_canvas_put_image_data(canvas: Handle, data_ptr: *mut u8, data_len: usize, x: i32, y: i32, w: i32, h: i32) -> () {
        if w <= 0 || h <= 0 { return; }
        let needed = (w as usize) * (h as usize) * 4;
        let Some(data) = unsafe { std::slice::from_raw_parts(data_ptr, data_len.min(needed)) }.get(..needed) else {
            return;
        };
        with_canvas(canvas, |c, _| {
            let brush = rgba_to_image_brush(data, w as u32, h as u32);
            let blend = peniko::BlendMode::default();
            c.scene.push_layer(Fill::NonZero, blend, 1.0, Affine::IDENTITY, &c.bounds(), None, None);
            c.scene.draw_image(brush.as_ref(), Affine::translate((x as f64, y as f64)));
            c.scene.pop_layer();
            c.dirty = true;
        });
    }
}

// ---------------------------------------------------------------------------
// Path2D
// ---------------------------------------------------------------------------

c_fn! {
    /// Create a Path2D handle, optionally parsing an SVG path `d` string.
    blitz_canvas_path_create(d_ptr: *const u8, d_len: usize) -> Handle {
        let d = unsafe { crate::state::in_str(d_ptr, d_len) }.unwrap_or("");
        with_state(|s| {
            s.next_path = s.next_path.wrapping_add(1).max(1);
            let h = s.next_path;
            s.paths.insert(h, path_util::parse_svg_path(d));
            h
        })
    }
}

c_fn! {
    /// Destroy a Path2D handle.
    blitz_canvas_path_destroy(path: Handle) -> () {
        with_state(|s| { s.paths.remove(&path); });
    }
}

c_fn! {
    /// Start a new subpath in `path`.
    blitz_canvas_path_move_to(path: Handle, x: f64, y: f64) -> () {
        with_path(path, |p| path_util::move_to(p, x, y));
    }
}

c_fn! {
    /// Append a line in `path`.
    blitz_canvas_path_line_to(path: Handle, x: f64, y: f64) -> () {
        with_path(path, |p| path_util::line_to(p, x, y));
    }
}

c_fn! {
    /// Append a cubic Bezier in `path`.
    blitz_canvas_path_bezier_curve_to(path: Handle, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) -> () {
        with_path(path, |p| path_util::bezier_curve_to(p, c1x, c1y, c2x, c2y, x, y));
    }
}

c_fn! {
    /// Append a quadratic Bezier in `path`.
    blitz_canvas_path_quadratic_curve_to(path: Handle, cx: f64, cy: f64, x: f64, y: f64) -> () {
        with_path(path, |p| path_util::quadratic_curve_to(p, cx, cy, x, y));
    }
}

c_fn! {
    /// Append a circular arc in `path`.
    blitz_canvas_path_arc(path: Handle, x: f64, y: f64, r: f64, start: f64, end: f64, ccw: bool) -> () {
        with_path(path, |p| path_util::arc(p, x, y, r, start, end, ccw));
    }
}

c_fn! {
    /// Append an arc tangent to two lines in `path`.
    blitz_canvas_path_arc_to(path: Handle, x1: f64, y1: f64, x2: f64, y2: f64, r: f64) -> () {
        with_path(path, |p| path_util::arc_to(p, x1, y1, x2, y2, r));
    }
}

c_fn! {
    /// Append an elliptical arc in `path`.
    blitz_canvas_path_ellipse(path: Handle, x: f64, y: f64, rx: f64, ry: f64, rotation: f64, start: f64, end: f64, ccw: bool) -> () {
        with_path(path, |p| path_util::ellipse(p, x, y, rx, ry, rotation, start, end, ccw));
    }
}

c_fn! {
    /// Append a closed rectangle subpath to `path`.
    blitz_canvas_path_rect(path: Handle, x: f64, y: f64, w: f64, h: f64) -> () {
        with_path(path, |p| path_util::rect(p, x, y, w, h));
    }
}

c_fn! {
    /// Append a rounded rectangle subpath to `path`.
    blitz_canvas_path_round_rect(path: Handle, x: f64, y: f64, w: f64, h: f64, radii_ptr: *const u8, radii_len: usize) -> () {
        let radii = unsafe { crate::state::in_str(radii_ptr, radii_len) }
            .map(parse_f64_list).unwrap_or_default();
        with_path(path, |p| path_util::round_rect(p, x, y, w, h, &radii));
    }
}

c_fn! {
    /// Close the current subpath of `path`.
    blitz_canvas_path_close(path: Handle) -> () {
        with_path(path, |p| p.close_path());
    }
}

c_fn! {
    /// Append `src` transformed by (a..f) into `dst`.
    blitz_canvas_path_add_path(
        dst: Handle, src: Handle,
        a: f64, b: f64, c: f64, d: f64, e: f64, f: f64,
    ) -> () {
        let src_path = with_state(|s| s.paths.get(&src).cloned());
        with_path(dst, |p| {
            if let Some(src_path) = src_path {
                path_util::add_path(p, &src_path, Affine::new([a, b, c, d, e, f]));
            }
        });
    }
}

c_fn! {
    /// Fill `path` with the active fill style (rule: 0 nonzero, 1 evenodd).
    blitz_canvas_fill_path(canvas: Handle, path: Handle, rule: u32) -> () {
        with_canvas_paths(canvas, |c, s, paths| {
            if let Some(p) = paths.get(&path).cloned() {
                c.fill_path(&p, fill_rule(rule), s);
            }
        });
    }
}

c_fn! {
    /// Stroke `path` with the active stroke style.
    blitz_canvas_stroke_path(canvas: Handle, path: Handle) -> () {
        with_canvas_paths(canvas, |c, s, paths| {
            if let Some(p) = paths.get(&path).cloned() {
                c.stroke_path(&p, s);
            }
        });
    }
}

c_fn! {
    /// Clip to `path` (rule: 0 nonzero, 1 evenodd).
    blitz_canvas_clip_path(canvas: Handle, path: Handle, rule: u32) -> () {
        with_canvas_paths(canvas, |c, _, paths| {
            if let Some(p) = paths.get(&path).cloned() {
                c.path = p;
                c.clip(fill_rule(rule));
            }
        });
    }
}

c_fn! {
    /// Test whether (x, y) lies inside `path` in canvas space.
    blitz_canvas_is_point_in_path2d(canvas: Handle, path: Handle, x: f64, y: f64, rule: u32) -> bool {
        with_canvas_paths(canvas, |c, _, paths| {
            let p = paths.get(&path)?;
            let inv = c.state.transform.inverse();
            let q = inv * Point::new(x, y);
            Some(point_in_path(p, q.x, q.y, rule))
        }).flatten().unwrap_or(false)
    }
}

c_fn! {
    /// Test whether (x, y) lies within the stroked outline of `path`.
    blitz_canvas_is_point_in_stroke2d(canvas: Handle, path: Handle, x: f64, y: f64) -> bool {
        with_canvas_paths(canvas, |c, _, paths| {
            let p = paths.get(&path)?;
            let inv = c.state.transform.inverse();
            let q = inv * Point::new(x, y);
            Some(stroke_contains(p, &c.state.stroke_style(), q))
        }).flatten().unwrap_or(false)
    }
}

/// Expose `State` type to keep imports tidy for generated bindings checks.
#[allow(dead_code)]
fn _state_type(_: &State) {}
