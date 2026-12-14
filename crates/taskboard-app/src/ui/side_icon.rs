//! The sidebar's line icons, drawn from the approved design's SVG paths on a 16-unit grid (stroke
//! 1.4, round ends). [`outline`] turns a path's `M L H V C A Z` commands, absolute or relative,
//! into polylines; arcs and curves are flattened.
use gpui_kit::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideIcon {
    Needs,
    Projects,
    Goals,
    Backlog,
    Ideas,
    Days,
    Releases,
    Gear,
    Clock,
    Chevron,
    ChevronDown,
    Filter,
    Check,
    X,
}

enum Shape {
    Path(&'static str),
    Circle(f32, f32, f32),
}

fn shapes(i: SideIcon) -> Vec<Shape> {
    use Shape::*;
    match i {
        SideIcon::Needs => vec![Path("M8 2.2a3.6 3.6 0 0 0-3.6 3.6v2.4L3 10.6h10l-1.4-2.4V5.8A3.6 3.6 0 0 0 8 2.2Z"), Path("M6.5 12.6a1.6 1.6 0 0 0 3 0")],
        SideIcon::Projects => vec![Path("M2 4.5c0-.6.4-1 1-1h3l1.4 1.5H13c.6 0 1 .4 1 1v6c0 .6-.4 1-1 1H3c-.6 0-1-.4-1-1Z")],
        SideIcon::Goals => vec![Circle(8., 8., 5.6), Circle(8., 8., 2.6)],
        SideIcon::Backlog => vec![Path("M2.5 9.5 4 4h8l1.5 5.5v2.5c0 .6-.4 1-1 1h-9c-.6 0-1-.4-1-1Z"), Path("M2.5 9.5h3.2l.8 1.4h3l.8-1.4h3.2")],
        SideIcon::Ideas => vec![Path("M6 11.5h4M6.5 13.6h3"), Path("M8 2.2a4 4 0 0 0-2.3 7.3c.3.3.5.7.5 1.1v.9h3.6v-.9c0-.4.2-.8.5-1.1A4 4 0 0 0 8 2.2Z")],
        SideIcon::Days => vec![Path("M3.7 3.2h8.6a1.2 1.2 0 0 1 1.2 1.2v7.9a1.2 1.2 0 0 1-1.2 1.2H3.7a1.2 1.2 0 0 1-1.2-1.2V4.4a1.2 1.2 0 0 1 1.2-1.2Z"), Path("M2.5 6.5h11M5.5 2v2.4M10.5 2v2.4")],
        SideIcon::Releases => vec![Path("M8.6 2.5H13.5v4.9L7.6 13.3a1 1 0 0 1-1.4 0L2.7 9.8a1 1 0 0 1 0-1.4Z"), Circle(11., 5., 0.9)],
        SideIcon::Gear => vec![
            Circle(8., 8., 2.1),
            Path("M8 1.8v1.6M8 12.6v1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M1.8 8h1.6M12.6 8h1.6M3.6 12.4l1.1-1.1M11.3 4.7l1.1-1.1"),
            Circle(8., 8., 4.3),
        ],
        SideIcon::Clock => vec![Circle(8., 8., 5.6), Path("M8 4.8V8l2.2 1.4")],
        SideIcon::Chevron => vec![Path("M4 10l4-4 4 4")],
        SideIcon::ChevronDown => vec![Path("M4 6l4 4 4-4")],
        SideIcon::Filter => vec![Path("M3 4h10M5 8h6M7 12h2")],
        SideIcon::Check => vec![Path("m3.5 8.5 3 3 6-7")],
        SideIcon::X => vec![Path("m4.5 4.5 7 7m0-7-7 7")],
    }
}

/// One polyline of a path, and whether it closes.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub pts: Vec<(f32, f32)>,
    pub closed: bool,
}

/// The numbers and command letters of a path, in order ("-.6", ".4.6" and "1.1-1.1" split right).
fn tokens(d: &str) -> Vec<Result<char, f32>> {
    let mut out = Vec::new();
    let mut num = String::new();
    let flush = |num: &mut String, out: &mut Vec<Result<char, f32>>| {
        if !num.is_empty() {
            out.push(Err(num.parse().unwrap_or(0.)));
            num.clear();
        }
    };
    for c in d.chars() {
        match c {
            '0'..='9' => num.push(c),
            '.' if num.contains('.') => {
                flush(&mut num, &mut out);
                num.push('.');
            }
            '.' => num.push('.'),
            '-' => {
                flush(&mut num, &mut out);
                num.push('-');
            }
            ' ' | ',' => flush(&mut num, &mut out),
            c if c.is_ascii_alphabetic() => {
                flush(&mut num, &mut out);
                out.push(Ok(c));
            }
            _ => flush(&mut num, &mut out),
        }
    }
    flush(&mut num, &mut out);
    out
}

/// An SVG arc from `p0` to `p1` as points (the spec's endpoint-to-centre conversion), `p0` left out.
fn arc(p0: (f32, f32), r: (f32, f32), rot: f32, large: bool, sweep: bool, p1: (f32, f32)) -> Vec<(f32, f32)> {
    let (mut rx, mut ry) = (r.0.abs(), r.1.abs());
    if rx == 0. || ry == 0. || p0 == p1 {
        return vec![p1];
    }
    let (s, c) = rot.to_radians().sin_cos();
    let (dx, dy) = ((p0.0 - p1.0) / 2., (p0.1 - p1.1) / 2.);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let l = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if l > 1. {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let k = if den == 0. { 0. } else { (num / den).sqrt() * if large == sweep { -1. } else { 1. } };
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let (cx, cy) = (c * cx1 - s * cy1 + (p0.0 + p1.0) / 2., s * cx1 + c * cy1 + (p0.1 + p1.1) / 2.);
    let ang = |ux: f32, uy: f32| uy.atan2(ux);
    let a0 = ang((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut da = ang((-x1 - cx1) / rx, (-y1 - cy1) / ry) - a0;
    let tau = std::f32::consts::TAU;
    if sweep && da < 0. {
        da += tau;
    } else if !sweep && da > 0. {
        da -= tau;
    }
    let n = ((da.abs() / tau) * 32.).ceil().max(2.) as usize;
    (1..=n)
        .map(|i| {
            let a = a0 + da * i as f32 / n as f32;
            let (ex, ey) = (rx * a.cos(), ry * a.sin());
            (c * ex - s * ey + cx, s * ex + c * ey + cy)
        })
        .chain(std::iter::once(p1))
        .collect()
}

/// A path's polylines.
pub fn outline(d: &str) -> Vec<Line> {
    let toks = tokens(d);
    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Vec<(f32, f32)> = Vec::new();
    let (mut at, mut start) = ((0f32, 0f32), (0f32, 0f32));
    let mut cmd = 'M';
    let mut i = 0;
    let nums = |i: &mut usize, n: usize| -> Option<Vec<f32>> {
        let v: Vec<f32> = toks.get(*i..*i + n)?.iter().map(|t| t.err()).collect::<Option<Vec<f32>>>()?;
        *i += n;
        Some(v)
    };
    let end = |cur: &mut Vec<(f32, f32)>, lines: &mut Vec<Line>, closed: bool| {
        if cur.len() > 1 {
            lines.push(Line { pts: std::mem::take(cur), closed });
        }
        cur.clear();
    };
    while i < toks.len() {
        if let Ok(c) = toks[i] {
            cmd = c;
            i += 1;
            if c == 'Z' || c == 'z' {
                end(&mut cur, &mut lines, true);
                at = start;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let off = |p: (f32, f32), at: (f32, f32)| if rel { (p.0 + at.0, p.1 + at.1) } else { p };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let Some(v) = nums(&mut i, 2) else { break };
                end(&mut cur, &mut lines, false);
                at = off((v[0], v[1]), at);
                start = at;
                cur.push(at);
                // Pairs after a moveto are linetos.
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let Some(v) = nums(&mut i, 2) else { break };
                at = off((v[0], v[1]), at);
                cur.push(at);
            }
            'H' => {
                let Some(v) = nums(&mut i, 1) else { break };
                at.0 = if rel { at.0 + v[0] } else { v[0] };
                cur.push(at);
            }
            'V' => {
                let Some(v) = nums(&mut i, 1) else { break };
                at.1 = if rel { at.1 + v[0] } else { v[0] };
                cur.push(at);
            }
            'C' => {
                let Some(v) = nums(&mut i, 6) else { break };
                let (c1, c2, p) = (off((v[0], v[1]), at), off((v[2], v[3]), at), off((v[4], v[5]), at));
                for k in 1..=8 {
                    let t = k as f32 / 8.;
                    let u = 1. - t;
                    let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
                    cur.push((w[0] * at.0 + w[1] * c1.0 + w[2] * c2.0 + w[3] * p.0, w[0] * at.1 + w[1] * c1.1 + w[2] * c2.1 + w[3] * p.1));
                }
                at = p;
            }
            'A' => {
                let Some(v) = nums(&mut i, 7) else { break };
                let p = off((v[5], v[6]), at);
                cur.extend(arc(at, (v[0], v[1]), v[2], v[3] != 0., v[4] != 0., p));
                at = p;
            }
            _ => i += 1,
        }
    }
    end(&mut cur, &mut lines, false);
    lines
}

fn circle(cx: f32, cy: f32, r: f32) -> Line {
    Line { pts: (0..48).map(|i| i as f32 * std::f32::consts::TAU / 48.).map(|a| (cx + r * a.cos(), cy + r * a.sin())).collect(), closed: true }
}

/// The icon's polylines on its 16-unit grid.
pub fn lines(i: SideIcon) -> Vec<Line> {
    shapes(i)
        .into_iter()
        .flat_map(|s| match s {
            Shape::Path(d) => outline(d),
            Shape::Circle(x, y, r) => vec![circle(x, y, r)],
        })
        .collect()
}

/// `kind` at `size` px in `color`, its stroke 1.4 of 16 units.
pub fn icon(kind: SideIcon, side: f32, color: Hsla) -> impl IntoElement {
    let ls = lines(kind);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let k = bounds.size.width.as_f32() / 16.;
            let o = bounds.origin;
            let u = |(x, y): (f32, f32)| point(o.x + px(x * k), o.y + px(y * k));
            let w = 1.4 * k;
            for l in &ls {
                let mut p = PathBuilder::stroke(px(w));
                p.move_to(u(l.pts[0]));
                for q in &l.pts[1..] {
                    p.line_to(u(*q));
                }
                if l.closed {
                    p.close();
                }
                if let Ok(p) = p.build() {
                    window.paint_path(p, color);
                }
                // Round ends: a dot the stroke's width at each end of an open line.
                if !l.closed {
                    for end in [l.pts[0], l.pts[l.pts.len() - 1]] {
                        let c = u(end);
                        let r = px(w / 2.);
                        window.paint_quad(fill(Bounds::new(point(c.x - r, c.y - r), size(r * 2., r * 2.)), color).corner_radii(r));
                    }
                }
            }
        },
    )
    .size(px(side))
    .flex_none()
}

#[cfg(test)]
mod tests {
    use super::{SideIcon, lines, outline, tokens};

    #[test]
    fn numbers_split_where_svg_runs_them_together() {
        let n: Vec<f32> = tokens("c0-.6.4-1 1-1").into_iter().filter_map(|t| t.err()).collect();
        assert_eq!(n, vec![0., -0.6, 0.4, -1., 1., -1.]);
    }

    #[test]
    fn a_moveto_then_pairs_draws_lines_and_z_closes() {
        let l = outline("m3.5 8.5 3 3 6-7");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].pts, vec![(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)]);
        assert!(!l[0].closed);
        let x = outline("m4.5 4.5 7 7m0-7-7 7");
        assert_eq!(x.len(), 2, "the second moveto starts a new line");
        assert_eq!(x[1].pts, vec![(11.5, 4.5), (4.5, 11.5)]);
        let z = outline("M2 2H6V6Z");
        assert!(z[0].closed);
        assert_eq!(z[0].pts, vec![(2., 2.), (6., 2.), (6., 6.)]);
    }

    #[test]
    fn an_arc_ends_where_it_says() {
        let l = outline("M6.5 12.6a1.6 1.6 0 0 0 3 0");
        let last = *l[0].pts.last().unwrap();
        assert_eq!(last, (9.5, 12.6));
        // A bell's clapper hangs below its line.
        assert!(l[0].pts.iter().any(|p| p.1 > 13.));
    }

    #[test]
    fn every_icon_stays_on_its_grid() {
        for i in [SideIcon::Needs, SideIcon::Projects, SideIcon::Goals, SideIcon::Backlog, SideIcon::Ideas, SideIcon::Days, SideIcon::Releases, SideIcon::Gear, SideIcon::Clock, SideIcon::Chevron, SideIcon::ChevronDown, SideIcon::Filter, SideIcon::Check, SideIcon::X] {
            let ls = lines(i);
            assert!(!ls.is_empty(), "{i:?} draws something");
            for l in ls {
                assert!(l.pts.iter().all(|p| (0. ..=16.).contains(&p.0) && (0. ..=16.).contains(&p.1)), "{i:?} stays inside 16 units");
            }
        }
    }
}
