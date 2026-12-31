//! Canvas 2D text layout and rendering via parley + anyrender's `draw_glyphs`.

use std::cell::RefCell;

use anyrender::{AntiAliasing, GlyphPixelSnap, PaintScene};
use kurbo::Affine;
use parley::{FontFamily, FontWeight, GenericFamily, GlyphRun, LayoutContext, StyleProperty};
use peniko::{Brush, Fill, StyleRef};

use super::{CanvasState, CanvasSurface};
use crate::state::Handle;

thread_local! {
    static FONT_CTX: RefCell<parley::FontContext> = RefCell::new(parley::FontContext::new());
}

/// Parse a CSS/Canvas `font` shorthand such as `bold 20px sans-serif`.
pub(crate) fn parse_font(font: &str) -> (f32, u16, bool, String) {
    let mut size = 10.0;
    let mut weight = 400;
    let mut italic = false;
    let mut family = String::from("sans-serif");
    for token in font.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if lower == "bold" || lower == "700" {
            weight = 700;
        } else if lower == "normal" {
            // keep defaults
        } else if lower == "italic" || lower == "oblique" {
            italic = true;
        } else if lower.ends_with("px") {
            if let Some(v) = lower[..lower.len() - 2]
                .parse::<f32>()
                .ok()
                .filter(|v| *v > 0.0)
            {
                size = v;
            }
        } else if lower == "serif"
            || lower == "sans-serif"
            || lower == "monospace"
            || lower == "cursive"
            || lower == "fantasy"
            || lower == "system-ui"
        {
            family = lower;
        } else if !lower.is_empty() {
            family = token.trim_matches('"').trim_matches('\'').to_string();
        }
    }
    (size, weight, italic, family)
}

fn font_family(name: &str) -> FontFamily<'static> {
    match name {
        "serif" => FontFamily::from(GenericFamily::Serif),
        "monospace" => FontFamily::from(GenericFamily::Monospace),
        "cursive" => FontFamily::from(GenericFamily::Cursive),
        "fantasy" => FontFamily::from(GenericFamily::Fantasy),
        "system-ui" => FontFamily::from(GenericFamily::SystemUi),
        _ => FontFamily::from(GenericFamily::SansSerif),
    }
}

fn build_layout(text: &str, state: &CanvasState) -> parley::Layout<u32> {
    FONT_CTX.with(|fcx| {
        let mut fcx = fcx.borrow_mut();
        let mut lcx: LayoutContext<u32> = LayoutContext::new();
        let mut builder = lcx.ranged_builder(&mut fcx, text, 1.0, false);
        builder.push_default(StyleProperty::FontSize(state.font_size));
        builder.push_default(StyleProperty::FontFamily(font_family(&state.font_family)));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(
            state.font_weight as f32,
        )));
        if state.font_weight >= 600 {
            // bold handled by weight
        }
        let mut layout = builder.build(text);
        layout.break_all_lines(None);
        layout
    })
}

fn line_width(line: &parley::Line<'_, u32>) -> f32 {
    let mut width = 0.0f32;
    for item in line.items() {
        if let parley::PositionedLayoutItem::GlyphRun(run) = item {
            width += run.advance();
        }
    }
    width
}

fn align_offset(state: &CanvasState, width: f32) -> f32 {
    match state.text_align {
        1 | 4 => -width,   // end / right
        2 => -width * 0.5, // center
        _ => 0.0,          // start / left
    }
}

fn baseline_offset(state: &CanvasState, ascent: f32, descent: f32) -> f32 {
    match state.text_baseline {
        1 => ascent,                   // top
        2 => (ascent - descent) * 0.5, // middle
        3 => -descent,                 // bottom
        4 => ascent * 0.8,             // hanging
        5 => -descent,                 // ideographic (approx)
        _ => 0.0,                      // alphabetic
    }
}

/// Return `[width, actualBoundingBoxAscent, actualBoundingBoxDescent,
/// fontBoundingBoxAscent, fontBoundingBoxDescent]` for `text`.
pub(crate) fn measure_text(text: &str, state: &CanvasState, out: &mut [u8]) -> i32 {
    let layout = build_layout(text, state);
    let mut width = 0.0f32;
    let mut ascent = 0.0f32;
    let mut descent = 0.0f32;
    for line in layout.lines() {
        width = width.max(line_width(&line));
        for item in line.items() {
            if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                let m = run.run().font_metrics();
                ascent = ascent.max(m.ascent);
                descent = descent.max(m.descent);
            }
        }
    }
    let values = [width, ascent, descent, ascent, descent];
    let bytes: &[u8] = bytemuck::cast_slice(&values);
    if out.len() < bytes.len() {
        return -2;
    }
    out[..bytes.len()].copy_from_slice(bytes);
    bytes.len() as i32
}

/// Draw `text` at `(x, y)` using either fill or stroke style.
pub(crate) fn draw_text(
    surface: &mut CanvasSurface,
    text: &str,
    x: f64,
    y: f64,
    max_width: Option<f64>,
    stroke: bool,
    gradients: &std::collections::HashMap<Handle, peniko::Gradient>,
) {
    if text.is_empty() {
        return;
    }
    let layout = build_layout(text, &surface.state);
    let state = surface.state.clone();
    let mut max_line_width = 0.0f32;
    let mut line_ascent = 0.0f32;
    let mut line_descent = 0.0f32;
    for line in layout.lines() {
        max_line_width = line_width(&line).max(max_line_width);
    }
    for line in layout.lines() {
        for item in line.items() {
            let parley::PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let m = run.run().font_metrics();
            line_ascent = line_ascent.max(m.ascent);
            line_descent = line_descent.max(m.descent);
        }
    }
    let scale_x = match max_width {
        Some(mw) if mw > 0.0 && max_line_width > mw as f32 => (mw as f32) / max_line_width,
        _ => 1.0,
    };

    surface.begin_composite();
    let mut baseline_y = y + baseline_offset(&state, line_ascent, line_descent) as f64;
    for line in layout.lines() {
        let x_off = align_offset(&state, line_width(&line) * scale_x) as f64;
        let line_transform = state
            .transform
            .pre_translate(kurbo::Vec2::new(x + x_off, baseline_y))
            .pre_scale_non_uniform(scale_x as f64, 1.0);
        for item in line.items() {
            let parley::PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            paint_glyph_run(
                &mut surface.scene,
                &run,
                line_transform,
                &state,
                stroke,
                gradients,
            );
        }
        baseline_y += (line_ascent + line_descent) as f64 * 1.2;
    }
    surface.end_composite();
    surface.dirty = true;
}

fn paint_glyph_run(
    scene: &mut anyrender::recording::Scene,
    run: &GlyphRun<'_, u32>,
    transform: Affine,
    state: &CanvasState,
    stroke: bool,
    gradients: &std::collections::HashMap<Handle, peniko::Gradient>,
) {
    let brush: Brush = if stroke {
        state.stroke.resolve(gradients, state.global_alpha)
    } else {
        state.fill.resolve(gradients, state.global_alpha)
    }
    .unwrap_or(Brush::Solid(peniko::Color::TRANSPARENT));
    let style = if stroke {
        StyleRef::Stroke(&state.stroke_style())
    } else {
        StyleRef::Fill(Fill::NonZero)
    };
    scene.draw_glyphs(
        run.run().font(),
        run.run().font_size(),
        GlyphPixelSnap::None,
        bytemuck::cast_slice(run.run().normalized_coords()),
        kurbo::Vec2::ZERO,
        style,
        peniko::BrushRef::from(&brush),
        1.0,
        transform,
        None,
        run.positioned_glyphs().map(|g| anyrender::Glyph {
            id: g.id,
            x: g.x,
            y: g.y,
        }),
        AntiAliasing::Enabled,
    );
}
