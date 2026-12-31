//! Shared `kurbo::BezPath` builders and SVG path-data parser.
//!
//! Used by both the current path of a `CanvasRenderingContext2D` and standalone
//! `Path2D` objects so their geometry semantics stay identical.

use kurbo::{BezPath, PathEl, Point, Rect, Shape};

pub fn path_end(path: &BezPath) -> Option<Point> {
    match path.elements().last()? {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => Some(*p),
        PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => Some(*p),
        _ => None,
    }
}

pub fn move_to(path: &mut BezPath, x: f64, y: f64) {
    path.move_to((x, y));
}

pub fn line_to(path: &mut BezPath, x: f64, y: f64) {
    path.line_to((x, y));
}

pub fn bezier_curve_to(path: &mut BezPath, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
    path.curve_to((c1x, c1y), (c2x, c2y), (x, y));
}

pub fn quadratic_curve_to(path: &mut BezPath, cx: f64, cy: f64, x: f64, y: f64) {
    path.quad_to((cx, cy), (x, y));
}

pub fn arc(path: &mut BezPath, x: f64, y: f64, r: f64, start: f64, end: f64, ccw: bool) {
    let r = r.max(0.0);
    let sweep = if ccw { start - end } else { end - start };
    let segments = ((sweep.abs() / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(2, 360);
    for i in 0..=segments {
        let a = start + sweep * (i as f64 / segments as f64);
        let px = x + r * a.cos();
        let py = y + r * a.sin();
        if i == 0 {
            path.move_to((px, py));
        } else {
            path.line_to((px, py));
        }
    }
}

pub fn arc_to(path: &mut BezPath, x1: f64, y1: f64, x2: f64, y2: f64, r: f64) {
    let p0 = path_end(path).unwrap_or(Point::ZERO);
    let r = r.max(0.0);
    if r <= 0.0 {
        path.line_to((x1, y1));
        path.line_to((x2, y2));
        return;
    }
    let (ux0, uy0) = (p0.x - x1, p0.y - y1);
    let (ux1, uy1) = (x2 - x1, y2 - y1);
    let len0 = (ux0 * ux0 + uy0 * uy0).sqrt();
    let len1 = (ux1 * ux1 + uy1 * uy1).sqrt();
    if len0 < 1e-9 || len1 < 1e-9 {
        path.line_to((x1, y1));
        path.line_to((x2, y2));
        return;
    }
    let angle = ((ux0 * ux1 + uy0 * uy1) / (len0 * len1))
        .clamp(-1.0, 1.0)
        .acos();
    if angle.abs() < 1e-6 {
        path.line_to((x1, y1));
        return;
    }
    let t = (r / (angle / 2.0).tan()).min(len0).min(len1);
    let r_eff = t * (angle / 2.0).tan();
    let (a_x, a_y) = (x1 + ux0 / len0 * t, y1 + uy0 / len0 * t);
    let (b_x, b_y) = (x1 + ux1 / len1 * t, y1 + uy1 / len1 * t);
    let (bx, by) = (ux0 / len0 + ux1 / len1, uy0 / len0 + uy1 / len1);
    let blen = (bx * bx + by * by).sqrt().max(1e-9);
    let (bx, by) = (bx / blen, by / blen);
    let dist = r_eff / (angle / 2.0).sin();
    let cx = x1 + bx * dist;
    let cy = y1 + by * dist;
    let a0 = (a_y - cy).atan2(a_x - cx);
    let mut a1 = (b_y - cy).atan2(b_x - cx);
    let ccw = (a_x - cx) * (b_y - cy) - (a_y - cy) * (b_x - cx) < 0.0;
    if !ccw && a1 < a0 {
        a1 += std::f64::consts::TAU;
    }
    if ccw && a1 > a0 {
        a1 -= std::f64::consts::TAU;
    }
    let segs = 12;
    for i in 0..=segs {
        let a = a0 + (a1 - a0) * (i as f64 / segs as f64);
        path.line_to((cx + r_eff * a.cos(), cy + r_eff * a.sin()));
    }
    path.line_to((x2, y2));
}

#[allow(clippy::too_many_arguments)]
pub fn ellipse(
    path: &mut BezPath,
    x: f64,
    y: f64,
    rx: f64,
    ry: f64,
    rotation: f64,
    start: f64,
    end: f64,
    ccw: bool,
) {
    let (rx, ry) = (rx.max(0.0), ry.max(0.0));
    let sweep = if ccw { start - end } else { end - start };
    let segments = ((sweep.abs() / (std::f64::consts::PI / 36.0)).ceil() as usize).clamp(2, 360);
    let cos_r = rotation.cos();
    let sin_r = rotation.sin();
    for i in 0..=segments {
        let a = start + sweep * (i as f64 / segments as f64);
        let (ex, ey) = (rx * a.cos(), ry * a.sin());
        let px = x + ex * cos_r - ey * sin_r;
        let py = y + ex * sin_r + ey * cos_r;
        if i == 0 {
            path.move_to((px, py));
        } else {
            path.line_to((px, py));
        }
    }
}

pub fn rect(path: &mut BezPath, x: f64, y: f64, w: f64, h: f64) {
    let r = Rect::new(x, y, x + w, y + h);
    path.extend(r.to_path(0.1));
}

pub fn round_rect(path: &mut BezPath, x: f64, y: f64, w: f64, h: f64, radii: &[f64]) {
    let w = w.max(0.0);
    let h = h.max(0.0);
    let default_r = w.min(h) * 0.25;
    let r = if radii.is_empty() {
        [default_r; 4]
    } else {
        let get = |i: usize| radii[i.min(radii.len() - 1)].max(0.0);
        let max_r = (w / 2.0).min(h / 2.0);
        [
            get(0).min(max_r),
            get(1).min(max_r),
            get(2).min(max_r),
            get(3).min(max_r),
        ]
    };
    let (tl, tr, br, bl) = (r[0], r[1], r[2], r[3]);
    path.move_to((x + tl, y));
    path.line_to((x + w - tr, y));
    if tr > 0.0 {
        path.quad_to((x + w, y), (x + w, y + tr));
    }
    path.line_to((x + w, y + h - br));
    if br > 0.0 {
        path.quad_to((x + w, y + h), (x + w - br, y + h));
    }
    path.line_to((x + bl, y + h));
    if bl > 0.0 {
        path.quad_to((x, y + h), (x, y + h - bl));
    }
    path.line_to((x, y + tl));
    if tl > 0.0 {
        path.quad_to((x, y), (x + tl, y));
    }
    path.close_path();
}

pub fn add_path(dst: &mut BezPath, src: &BezPath, affine: kurbo::Affine) {
    for el in src.elements() {
        match *el {
            PathEl::MoveTo(p) => dst.move_to(affine * p),
            PathEl::LineTo(p) => dst.line_to(affine * p),
            PathEl::QuadTo(c, p) => dst.quad_to(affine * c, affine * p),
            PathEl::CurveTo(c1, c2, p) => dst.curve_to(affine * c1, affine * c2, affine * p),
            PathEl::ClosePath => dst.close_path(),
        }
    }
}

/// Point-in-path test supporting both nonzero winding and even-odd rules.
pub fn contains(path: &BezPath, x: f64, y: f64, rule: u32) -> bool {
    if rule != 1 {
        return path.contains(Point::new(x, y));
    }
    // Even-odd: flatten each segment and count crossings of the +x ray.
    let mut crossings = 0usize;
    let mut cur = Point::ZERO;
    let mut start = Point::ZERO;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                cur = p;
                start = p;
            }
            PathEl::LineTo(p) => {
                crossings += ray_crossings(cur, p, x, y);
                cur = p;
            }
            PathEl::QuadTo(c, p) => {
                let mut prev = cur;
                for i in 1..=8 {
                    let t = i as f64 / 8.0;
                    let nt = 1.0 - t;
                    let q = Point::new(
                        nt * nt * cur.x + 2.0 * nt * t * c.x + t * t * p.x,
                        nt * nt * cur.y + 2.0 * nt * t * c.y + t * t * p.y,
                    );
                    crossings += ray_crossings(prev, q, x, y);
                    prev = q;
                }
                cur = p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                let mut prev = cur;
                for i in 1..=12 {
                    let t = i as f64 / 12.0;
                    let nt = 1.0 - t;
                    let q = Point::new(
                        nt * nt * nt * cur.x
                            + 3.0 * nt * nt * t * c1.x
                            + 3.0 * nt * t * t * c2.x
                            + t * t * t * p.x,
                        nt * nt * nt * cur.y
                            + 3.0 * nt * nt * t * c1.y
                            + 3.0 * nt * t * t * c2.y
                            + t * t * t * p.y,
                    );
                    crossings += ray_crossings(prev, q, x, y);
                    prev = q;
                }
                cur = p;
            }
            PathEl::ClosePath => {
                crossings += ray_crossings(cur, start, x, y);
                cur = start;
            }
        }
    }
    crossings % 2 == 1
}

fn ray_crossings(a: Point, b: Point, x: f64, y: f64) -> usize {
    if (a.y > y) == (b.y > y) {
        return 0;
    }
    let x_intersect = a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y);
    if x_intersect > x { 1 } else { 0 }
}

/// W3C SVG 1.1 appendix F.6.5 endpoint-to-center elliptical arc conversion.
#[allow(clippy::too_many_arguments)]
fn svg_arc_to(
    path: &mut BezPath,
    start: Point,
    end: Point,
    mut rx: f64,
    mut ry: f64,
    phi: f64,
    large_arc: bool,
    sweep: bool,
) {
    if (start - end).hypot() < 1e-9 || rx <= 0.0 || ry <= 0.0 {
        path.line_to(end);
        return;
    }
    let (cos_p, sin_p) = (phi.cos(), phi.sin());
    let dx2 = (start.x - end.x) / 2.0;
    let dy2 = (start.y - end.y) / 2.0;
    let x1p = cos_p * dx2 + sin_p * dy2;
    let y1p = -sin_p * dx2 + cos_p * dy2;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = (rx * rx * y1p * y1p + ry * ry * x1p * x1p).max(1e-18);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);
    let cx = cos_p * cxp - sin_p * cyp + (start.x + end.x) / 2.0;
    let cy = sin_p * cxp + cos_p * cyp + (start.y + end.y) / 2.0;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = uy.atan2(ux);
    let mut delta = (ux * vx + uy * vy).clamp(-1.0, 1.0).acos();
    if !sweep && delta > 0.0 {
        delta -= std::f64::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f64::consts::TAU;
    }
    // `ellipse` starts a fresh subpath; when chaining arcs we need a line_to
    // from the current pen to the arc start (which coincides with `start`).
    let before = path.elements().len();
    ellipse(path, cx, cy, rx, ry, phi, theta1, theta1 + delta, !sweep);
    let elems = path.elements_mut();
    if before > 0 && elems.len() > before && matches!(elems[before], PathEl::MoveTo(_)) {
        elems[before] = PathEl::LineTo(start);
    }
}

/// Parse an SVG path `d` attribute (M/m L/l H/h V/v C/c S/s Q/q T/t A/a Z/z).
pub fn parse_svg_path(d: &str) -> BezPath {
    struct Parser<'a> {
        tokens: Vec<&'a str>,
        pos: usize,
        cur: Point,
        start: Point,
        last_ctrl: Option<Point>,
    }

    impl Parser<'_> {
        fn next_num(&mut self) -> Option<f64> {
            let tok = *self.tokens.get(self.pos)?;
            self.pos += 1;
            tok.parse::<f64>().ok()
        }

        fn next_pair(&mut self) -> Option<(f64, f64)> {
            let x = self.next_num()?;
            let y = self.next_num()?;
            Some((x, y))
        }
    }

    let mut tokens: Vec<&str> = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
        } else if b.is_ascii_alphabetic() {
            let s = i;
            i += 1;
            tokens.push(&d[s..i]);
        } else if b == b'+' || b == b'-' || b == b'.' || b.is_ascii_digit() {
            let s = i;
            if b == b'+' || b == b'-' {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                let e = i;
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == e + 1 || (i == e + 2 && (bytes[e + 1] == b'+' || bytes[e + 1] == b'-')) {
                    i = e;
                }
            }
            tokens.push(&d[s..i]);
        } else {
            i += 1;
        }
    }

    let mut p = Parser {
        tokens,
        pos: 0,
        cur: Point::ZERO,
        start: Point::ZERO,
        last_ctrl: None,
    };
    let mut path = BezPath::new();
    let mut cmd = '\0';

    while p.pos < p.tokens.len() {
        let tok = p.tokens[p.pos];
        if tok.len() == 1 && tok.as_bytes()[0].is_ascii_alphabetic() {
            cmd = tok.as_bytes()[0] as char;
            p.pos += 1;
        } else if cmd == '\0' {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let up = cmd.to_ascii_uppercase();
        let base = if rel { p.cur } else { Point::ZERO };

        match up {
            'M' => {
                let Some((x, y)) = p.next_pair() else { break };
                let pt = Point::new(x + base.x, y + base.y);
                path.move_to(pt);
                p.cur = pt;
                p.start = pt;
                p.last_ctrl = None;
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let Some((x, y)) = p.next_pair() else { break };
                let pt = Point::new(x + base.x, y + base.y);
                path.line_to(pt);
                p.cur = pt;
                p.last_ctrl = None;
            }
            'H' => {
                let Some(x) = p.next_num() else { break };
                let pt = Point::new(x + base.x, p.cur.y);
                path.line_to(pt);
                p.cur = pt;
                p.last_ctrl = None;
            }
            'V' => {
                let Some(y) = p.next_num() else { break };
                let pt = Point::new(p.cur.x, y + base.y);
                path.line_to(pt);
                p.cur = pt;
                p.last_ctrl = None;
            }
            'C' => {
                let Some((x1, y1)) = p.next_pair() else { break };
                let Some((x2, y2)) = p.next_pair() else { break };
                let Some((x, y)) = p.next_pair() else { break };
                let c1 = Point::new(x1 + base.x, y1 + base.y);
                let c2 = Point::new(x2 + base.x, y2 + base.y);
                let pt = Point::new(x + base.x, y + base.y);
                path.curve_to(c1, c2, pt);
                p.cur = pt;
                p.last_ctrl = Some(c2);
            }
            'S' => {
                let c1 = p
                    .last_ctrl
                    .map(|c| Point::new(2.0 * p.cur.x - c.x, 2.0 * p.cur.y - c.y))
                    .unwrap_or(p.cur);
                let Some((x2, y2)) = p.next_pair() else { break };
                let Some((x, y)) = p.next_pair() else { break };
                let c2 = Point::new(x2 + base.x, y2 + base.y);
                let pt = Point::new(x + base.x, y + base.y);
                path.curve_to(c1, c2, pt);
                p.cur = pt;
                p.last_ctrl = Some(c2);
            }
            'Q' => {
                let Some((cx, cy)) = p.next_pair() else { break };
                let Some((x, y)) = p.next_pair() else { break };
                let c = Point::new(cx + base.x, cy + base.y);
                let pt = Point::new(x + base.x, y + base.y);
                path.quad_to(c, pt);
                p.cur = pt;
                p.last_ctrl = Some(c);
            }
            'T' => {
                let c = p
                    .last_ctrl
                    .map(|c| Point::new(2.0 * p.cur.x - c.x, 2.0 * p.cur.y - c.y))
                    .unwrap_or(p.cur);
                let Some((x, y)) = p.next_pair() else { break };
                let pt = Point::new(x + base.x, y + base.y);
                path.quad_to(c, pt);
                p.cur = pt;
                p.last_ctrl = Some(c);
            }
            'A' => {
                let Some((rx, ry)) = p.next_pair() else { break };
                let Some(rotation) = p.next_num() else { break };
                let Some((large_arc, sweep_flag)) = p.next_pair() else {
                    break;
                };
                let Some((x, y)) = p.next_pair() else { break };
                let pt = Point::new(x + base.x, y + base.y);
                svg_arc_to(
                    &mut path,
                    p.cur,
                    pt,
                    rx.abs(),
                    ry.abs(),
                    rotation.to_radians(),
                    large_arc != 0.0,
                    sweep_flag != 0.0,
                );
                p.cur = pt;
                p.last_ctrl = None;
            }
            'Z' => {
                path.close_path();
                p.cur = p.start;
                p.last_ctrl = None;
                cmd = '\0';
            }
            _ => break,
        }
    }
    path
}
