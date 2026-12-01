//! The first 15 drawing tools: lines, channels,
//! shapes, text, measurements, Fibonacci tools and positions. Long and short
//! positions are one tool with two kinds.

use core::fmt::Write;

use crate::error::{Error, Result};
use crate::frame::{LabelBg, LineDash, StrokeStyle, TextAlign};
use crate::geom::{PointPx, RectPx, Rgba};
use crate::text::StackStr;

use super::{
    Anchor, AnchorCount, DrawingCtx, DrawingData, DrawingStyle, DrawingTool, FrameBuilder, HitPart,
    Label, Param, clip_line, crisp, distance_to_segment, point_in_polygon,
};

/// Kinds of the first batch.
pub(crate) const FIRST_KINDS: [&str; 16] = [
    "trend_line",
    "ray",
    "extended_line",
    "horizontal_line",
    "horizontal_ray",
    "vertical_line",
    "parallel_channel",
    "rectangle",
    "ellipse",
    "text",
    "price_range",
    "date_range",
    "fib_retracement",
    "fib_extension",
    "long_position",
    "short_position",
];

const SHAPES: [Shape; 16] = [
    Shape::Trend,
    Shape::Ray,
    Shape::Extended,
    Shape::HLine,
    Shape::HRay,
    Shape::VLine,
    Shape::Channel,
    Shape::Rect,
    Shape::Ellipse,
    Shape::Text,
    Shape::PriceRange,
    Shape::DateRange,
    Shape::FibRetracement,
    Shape::FibExtension,
    Shape::Position { long: true },
    Shape::Position { long: false },
];

/// Default Fibonacci retracement levels.
const RETRACEMENT: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
/// Default Fibonacci extension levels.
const EXTENSION: [f64; 8] = [0.0, 0.382, 0.618, 1.0, 1.272, 1.618, 2.0, 2.618];
/// At most this many levels.
const MAX_LEVELS: usize = 24;
/// Longest currency sign of a position (bytes).
const MAX_CURRENCY: usize = 8;
/// Segments of an ellipse.
const ELLIPSE_SEGMENTS: usize = 64;
/// Profit and loss areas of positions.
const PROFIT: Rgba = Rgba::hex(0x0026_A69A).with_alpha(50);
const LOSS: Rgba = Rgba::hex(0x00EF_5350).with_alpha(50);
const WHITE: Rgba = Rgba::hex(0x00FF_FFFF);
/// Gap between a line and its label (CSS px).
const LABEL_GAP: f32 = 4.0;
/// Padding of a label's box, CSS px.
const LABEL_PADDING: f32 = 3.0;
/// Room kept between a position's labels and its handles, CSS px.
const HANDLE_GAP: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Trend,
    Ray,
    Extended,
    HLine,
    HRay,
    VLine,
    Channel,
    Rect,
    Ellipse,
    Text,
    PriceRange,
    DateRange,
    FibRetracement,
    FibExtension,
    Position { long: bool },
}

impl Shape {
    /// Clicks that create it.
    fn required(self) -> usize {
        match self {
            Self::HLine | Self::HRay | Self::VLine | Self::Text => 1,
            Self::Channel | Self::FibExtension => 3,
            _ => 2,
        }
    }

    /// Most anchors it has.
    fn max_anchors(self) -> usize {
        match self {
            Self::Position { .. } => 3,
            s => s.required(),
        }
    }
}

struct Builtin {
    kind: &'static str,
    shape: Shape,
    anchors: Vec<Anchor>,
    style: DrawingStyle,
    /// The text of a text; the currency sign of a position.
    text: String,
    levels: Vec<f64>,
    /// Units of a position, for its profit and loss labels.
    quantity: Option<f64>,
}

/// Factory of the built-in kinds.
pub(crate) fn builtin(data: &DrawingData) -> Result<Box<dyn DrawingTool>> {
    let k = FIRST_KINDS
        .iter()
        .position(|&k| k == data.kind)
        .ok_or(Error::InvalidArgument("unknown drawing kind"))?;
    let shape = SHAPES[k];
    if data.anchors.len() > shape.max_anchors() {
        return Err(Error::InvalidArgument("too many anchors"));
    }
    let levels = if is_fib(shape) {
        match data.param("levels") {
            Some(Param::Numbers(v)) if v.len() <= MAX_LEVELS && v.iter().all(|x| x.is_finite()) => {
                v.clone()
            }
            Some(_) => {
                return Err(Error::InvalidArgument(
                    "levels must be at most 24 finite numbers",
                ));
            }
            None if shape == Shape::FibExtension => EXTENSION.to_vec(),
            None => RETRACEMENT.to_vec(),
        }
    } else {
        Vec::new()
    };
    let text = match (shape, data.param("text")) {
        (Shape::Text, Some(Param::Text(s))) => s.clone(),
        (Shape::Text, Some(_)) => return Err(Error::InvalidArgument("text must be a text")),
        (Shape::Text, None) => "Text".into(),
        (Shape::Position { .. }, Some(_) | None) => match data.param("currency") {
            Some(Param::Text(s)) if s.len() <= MAX_CURRENCY => s.clone(),
            Some(_) => {
                return Err(Error::InvalidArgument(
                    "currency must be a text of at most 8 bytes",
                ));
            }
            None => String::new(),
        },
        _ => String::new(),
    };
    let quantity = match (shape, data.param("quantity")) {
        (Shape::Position { .. }, Some(Param::Number(q))) if q.is_finite() && *q > 0.0 => Some(*q),
        (Shape::Position { .. }, Some(_)) => {
            return Err(Error::InvalidArgument(
                "quantity must be a finite number above 0",
            ));
        }
        _ => None,
    };
    Ok(Box::new(Builtin {
        kind: FIRST_KINDS[k],
        shape,
        anchors: data.anchors.clone(),
        style: data.style,
        text,
        levels,
        quantity,
    }))
}

fn is_fib(s: Shape) -> bool {
    matches!(s, Shape::FibRetracement | Shape::FibExtension)
}

fn rect_of(p: PointPx, q: PointPx) -> RectPx {
    RectPx {
        x: p.x.min(q.x),
        y: p.y.min(q.y),
        w: (p.x - q.x).abs(),
        h: (p.y - q.y).abs(),
    }
}

fn inflate(r: RectPx, d: f32) -> RectPx {
    RectPx {
        x: r.x - d,
        y: r.y - d,
        w: r.w + 2.0 * d,
        h: r.h + 2.0 * d,
    }
}

fn near_rect_border(p: PointPx, r: RectPx, tol: f32) -> bool {
    inflate(r, tol).contains(p) && !inflate(r, -tol).contains(p)
}

/// The outline of `r`, on pixel centers for crisp 1-px lines.
fn outline(out: &mut FrameBuilder<'_>, r: RectPx, stroke: StrokeStyle) {
    let (x0, x1) = (crisp(r.x, stroke.width), crisp(r.right(), stroke.width));
    let (y0, y1) = (crisp(r.y, stroke.width), crisp(r.bottom(), stroke.width));
    let p = [
        PointPx { x: x0, y: y0 },
        PointPx { x: x1, y: y0 },
        PointPx { x: x1, y: y1 },
        PointPx { x: x0, y: y1 },
    ];
    for k in 0..4 {
        out.line(p[k], p[(k + 1) % 4], stroke);
    }
}

/// A point of the ellipse inscribed in `r`, at angle `k / n` turns.
fn ellipse_point(r: RectPx, k: usize, n: usize) -> PointPx {
    let t = core::f32::consts::TAU * k as f32 / n as f32;
    PointPx {
        x: r.x + r.w * 0.5 * (1.0 + t.cos()),
        y: r.y + r.h * 0.5 * (1.0 + t.sin()),
    }
}

fn write_duration(out: &mut impl Write, ms: i64) {
    let ms = ms.unsigned_abs();
    let (d, h, m) = (
        ms / 86_400_000,
        ms % 86_400_000 / 3_600_000,
        ms % 3_600_000 / 60_000,
    );
    let _ = match (d, h, m) {
        (0, 0, 0) => write!(out, "{}s", ms / 1000),
        (0, 0, m) => write!(out, "{m}m"),
        (0, h, 0) => write!(out, "{h}h"),
        (0, h, m) => write!(out, "{h}h {m}m"),
        (d, 0, _) => write!(out, "{d}d"),
        (d, h, _) => write!(out, "{d}d {h}h"),
    };
}

fn write_signed_price(ctx: &DrawingCtx<'_>, out: &mut impl Write, v: f64) {
    if v > 0.0 {
        let _ = out.write_char('+');
    }
    ctx.write_price(out, v);
}

/// What the places of a position's labels depend on (physical px).
struct PositionLabels {
    plot: RectPx,
    x0: f32,
    x1: f32,
    entry: f32,
    target: f32,
    stop: f32,
    line_height: f32,
    padding: f32,
    /// Distance from a handle's center that labels keep.
    clear: f32,
    /// Text widths of the target, stop and ratio labels, 0 for none.
    widths: [f32; 3],
}

impl PositionLabels {
    /// Centers of the target, stop and ratio labels. The first two are inside
    /// the bands and the ratio is on the entry line if they fit there. One
    /// that would cover another label or a handle goes outside the position,
    /// on its own side if there is room, else between the handles of a band
    /// or on the other side.
    fn layout(&self) -> [PointPx; 3] {
        let &Self {
            plot,
            entry,
            clear,
            target,
            stop,
            ..
        } = self;
        let box_h = self.line_height + 2.0 * self.padding;
        let center = (self.x0 + self.x1) * 0.5;
        let half = (self.x1 - self.x0) * 0.5;
        let fits = |w: f32| w * 0.5 + self.padding + clear <= half;
        let edges = [target, stop];
        let inner = edges.map(|e| {
            let d = self.line_height * 0.5 + 2.0;
            if e < entry { e + d } else { e - d }
        });
        let mut out = [inner[0], inner[1], entry].map(|y| PointPx { x: center, y });
        let top = entry.min(target).min(stop);
        let bottom = entry.max(target).max(stop);
        if bottom < plot.y || top > plot.bottom() {
            return out;
        }

        let has_ratio = self.widths[2] > 0.0;
        let ratio_inline = has_ratio && fits(self.widths[2]);
        // y of the labels placed so far.
        let mut placed = [None, None, ratio_inline.then_some(entry)];
        let on_line = if ratio_inline { box_h } else { 0.0 };
        let gap = box_h - 0.01;
        let row = clear + box_h * 0.5;
        let up = (top - row).min(entry - on_line);
        let down = (bottom + row).max(entry + on_line);
        for k in [0, 1, 2] {
            // A label of a line out of view stays at that line.
            let edge = [target, stop, entry][k];
            let at_line = k == 2 && (!has_ratio || ratio_inline);
            if at_line || edge < plot.y || edge > plot.bottom() {
                continue;
            }
            let free = |y: f32, placed: &[Option<f32>; 3]| {
                y - box_h * 0.5 >= plot.y
                    && y + box_h * 0.5 <= plot.bottom()
                    && placed
                        .iter()
                        .all(|p| p.is_none_or(|p| (p - y).abs() >= gap))
            };
            if let Some(&y) = inner.get(k) {
                let d = if edge < entry { entry - y } else { y - entry };
                if fits(self.widths[k]) && d >= box_h * 0.5 && free(y, &placed) {
                    placed[k] = Some(y);
                    continue;
                }
            }
            let above = match k {
                0 => target < entry || (target <= entry && stop > entry),
                1 => stop < entry || (stop <= entry && target > entry),
                _ => true,
            };
            let stack = |above: bool| {
                [0.0, 1.0, 2.0].into_iter().map(move |n| {
                    if above {
                        up - n * box_h
                    } else {
                        down + n * box_h
                    }
                })
            };
            // Inside the bands, next to the edges or the entry line.
            let first = if k == 2 {
                [entry, target, stop]
            } else {
                [edge, entry, edges[1 - k]]
            };
            let bands = first
                .into_iter()
                .flat_map(|e| [e - row, e + row])
                .filter(|&y| {
                    y > top
                        && y < bottom
                        && [entry, target, stop]
                            .iter()
                            .all(|r| (r - y).abs() >= row - 0.01)
                });
            let y = stack(above)
                .chain(bands)
                .chain(stack(!above))
                .find(|&y| free(y, &placed))
                // No room anywhere: in view.
                .unwrap_or_else(|| {
                    let y = if above { up } else { down };
                    y.max(plot.y + box_h * 0.5).min(plot.bottom() - box_h * 0.5)
                });
            out[k].y = y;
            placed[k] = Some(y);
            let reach = self.widths[k] * 0.5 + self.padding;
            let (lo, hi) = (plot.x + reach, plot.right() - reach);
            if self.x1 > plot.x && self.x0 < plot.right() && lo <= hi {
                out[k].x = center.max(lo).min(hi);
            }
        }
        out
    }
}

impl Builtin {
    fn label(&self, ctx: &DrawingCtx<'_>, align: TextAlign, bg: Option<Rgba>) -> Label {
        Label {
            font: ctx.font(self.style.font_size),
            color: if bg.is_some() { WHITE } else { self.style.text },
            align,
            bg: bg.map(|color| LabelBg {
                color,
                padding: ctx.px(crate::geom::Css(LABEL_PADDING)),
            }),
        }
    }

    fn point(&self, ctx: &DrawingCtx<'_>, k: usize) -> Option<PointPx> {
        ctx.point(*self.anchors.get(k)?)
    }

    fn two(&self, ctx: &DrawingCtx<'_>) -> Option<(PointPx, PointPx)> {
        Some((self.point(ctx, 0)?, self.point(ctx, 1)?))
    }

    /// Ends of a line tool inside the plot.
    fn line_ends(&self, ctx: &DrawingCtx<'_>) -> Option<(PointPx, PointPx)> {
        let (p, q) = self.two(ctx)?;
        let (back, fwd) = match self.shape {
            Shape::Ray => (false, true),
            Shape::Extended => (true, true),
            _ => (false, false),
        };
        clip_line(p, q, ctx.plot(), back, fwd)
    }

    /// The two lines of a parallel channel: `a`–`b` and its copy through `c`.
    fn channel(&self, ctx: &DrawingCtx<'_>) -> Option<[PointPx; 4]> {
        let (a, b) = self.two(ctx)?;
        let c = self.point(ctx, 2)?;
        let line_y = if (b.x - a.x).abs() > f32::EPSILON {
            a.y + (b.y - a.y) * (c.x - a.x) / (b.x - a.x)
        } else {
            a.y
        };
        let dy = c.y - line_y;
        Some([
            a,
            b,
            PointPx {
                x: b.x,
                y: b.y + dy,
            },
            PointPx {
                x: a.x,
                y: a.y + dy,
            },
        ])
    }

    /// Entry, target and stop of a position (the stop mirrors the target
    /// while it is being created).
    fn position(&self) -> Option<(Anchor, Anchor, Anchor)> {
        let (e, t) = (*self.anchors.first()?, *self.anchors.get(1)?);
        let s = self.anchors.get(2).copied().unwrap_or(Anchor {
            time: t.time,
            price: 2.0 * e.price - t.price,
        });
        Some((e, t, s))
    }

    /// Screen geometry of a position: x range, entry, target and stop y.
    fn position_geom(&self, ctx: &DrawingCtx<'_>) -> Option<(f32, f32, f32, f32, f32)> {
        let (e, t, s) = self.position()?;
        let (x0, x1) = (ctx.x_of(e.time)?, ctx.x_of(t.time)?);
        let (x0, x1) = (x0.min(x1), x0.max(x1).max(x0.min(x1) + 1.0));
        Some((
            x0,
            x1,
            ctx.y_of(e.price)?,
            ctx.y_of(t.price)?,
            ctx.y_of(s.price)?,
        ))
    }

    /// Prices and screen y of the Fibonacci levels, and their x range.
    fn fib_x(&self, ctx: &DrawingCtx<'_>) -> Option<(f32, f32)> {
        let (a, b) = self.two(ctx)?;
        match self.shape {
            Shape::FibExtension => {
                let c = self.point(ctx, 2)?;
                let w = (b.x - a.x).abs().max(ctx.bar_spacing().0 * 10.0);
                Some((c.x, c.x + w))
            }
            _ => Some((a.x.min(b.x), a.x.max(b.x))),
        }
    }

    fn fib_price(&self, level: f64) -> Option<f64> {
        let (a, b) = (self.anchors.first()?, self.anchors.get(1)?);
        Some(match self.shape {
            Shape::FibExtension => self.anchors.get(2)?.price + (b.price - a.price) * level,
            _ => b.price + (a.price - b.price) * level,
        })
    }

    fn text_box(&self, ctx: &DrawingCtx<'_>) -> Option<RectPx> {
        let p = self.point(ctx, 0)?;
        let font = ctx.font(self.style.font_size);
        let (w, h) = (ctx.text_width(&self.text, font), ctx.line_height(font));
        let pad = ctx.px(crate::geom::Css(3.0)).0;
        Some(RectPx {
            x: p.x - pad,
            y: p.y - h * 0.5 - pad,
            w: w + 2.0 * pad,
            h: h + 2.0 * pad,
        })
    }

    fn build_fib(&self, ctx: &DrawingCtx<'_>, out: &mut FrameBuilder<'_>, stroke: StrokeStyle) {
        let Some((x0, x1)) = self.fib_x(ctx) else {
            return;
        };
        let mut prev: Option<f32> = None;
        for (k, &level) in self.levels.iter().enumerate() {
            let Some(y) = self.fib_price(level).and_then(|p| ctx.y_of(p)) else {
                continue;
            };
            if let Some(py) = prev {
                // Alternate the band shade.
                let a = if k % 2 == 0 {
                    self.style.fill.a
                } else {
                    self.style.fill.a / 2
                };
                out.rect(
                    RectPx {
                        x: x0,
                        y: py.min(y),
                        w: x1 - x0,
                        h: (py - y).abs(),
                    },
                    self.style.fill.with_alpha(a),
                );
            }
            prev = Some(y);
        }
        let label = self.label(ctx, TextAlign::Right, None);
        let gap = ctx.px(crate::geom::Css(LABEL_GAP)).0;
        for &level in &self.levels {
            let Some(price) = self.fib_price(level) else {
                continue;
            };
            let Some(y) = ctx.y_of(price) else {
                continue;
            };
            let y = crisp(y, stroke.width);
            out.line(PointPx { x: x0, y }, PointPx { x: x1, y }, stroke);
            let mut s = StackStr::<64>::new();
            let _ = write!(s, "{level} (");
            ctx.write_price(&mut s, price);
            let _ = s.write_char(')');
            out.text(PointPx { x: x0 - gap, y }, s.as_str(), label);
        }
        let dashed = StrokeStyle {
            dash: LineDash::Dashed,
            ..stroke
        };
        let pts = (0..self.shape.required()).filter_map(|k| self.point(ctx, k));
        out.polyline(pts, dashed);
    }

    fn build_position(
        &self,
        ctx: &DrawingCtx<'_>,
        out: &mut FrameBuilder<'_>,
        stroke: StrokeStyle,
        long: bool,
    ) {
        let (Some((x0, x1, ye, yt, ys)), Some((e, t, s))) =
            (self.position_geom(ctx), self.position())
        else {
            return;
        };
        let band = |y: f32| RectPx {
            x: x0,
            y: ye.min(y),
            w: x1 - x0,
            h: (ye - y).abs(),
        };
        out.rect(band(yt), PROFIT);
        out.rect(band(ys), LOSS);
        let y = crisp(ye, stroke.width);
        out.line(PointPx { x: x0, y }, PointPx { x: x1, y }, stroke);
        let sign = if long { 1.0 } else { -1.0 };
        let pct = |p: f64| sign * (p - e.price) / e.price.abs() * 100.0;
        let mut labels = [const { StackStr::<64>::new() }; 3];
        let [target, stop, ratio] = &mut labels;
        for (name, a, label) in [("Target", t, target), ("Stop", s, stop)] {
            if let Some(q) = self.quantity {
                let pnl = sign * (a.price - e.price) * q;
                let minus = if pnl < 0.0 { '-' } else { '+' };
                let _ = write!(
                    label,
                    "{:+.2}% {minus}{}{:.2}",
                    pct(a.price),
                    self.text,
                    pnl.abs()
                );
            } else {
                let _ = write!(label, "{name} ");
                ctx.write_price(label, a.price);
                let _ = write!(label, " ({:+.2}%)", pct(a.price));
            }
        }
        let risk = (e.price - s.price).abs();
        if let Some(q) = self.quantity {
            let side = if long { "Long" } else { "Short" };
            let _ = write!(ratio, "{side} {q}");
            if risk > 0.0 {
                let _ = write!(ratio, "  R:R {:.2}", (t.price - e.price).abs() / risk);
            }
        } else if risk > 0.0 {
            let _ = write!(ratio, "R/R {:.2}", (t.price - e.price).abs() / risk);
        }
        let font = ctx.font(self.style.font_size);
        let at = PositionLabels {
            plot: ctx.plot(),
            x0,
            x1,
            entry: ye,
            target: yt,
            stop: ys,
            line_height: ctx.line_height(font),
            padding: ctx.px(crate::geom::Css(LABEL_PADDING)).0,
            clear: ctx
                .px(crate::geom::Css(
                    crate::chart::HANDLE_CSS * 0.5 + HANDLE_GAP,
                ))
                .0,
            widths: [0, 1, 2].map(|k: usize| ctx.text_width(labels[k].as_str(), font)),
        }
        .layout();
        let colors = [
            PROFIT.with_alpha(230),
            LOSS.with_alpha(230),
            self.style.line,
        ];
        for ((label, pos), color) in labels.iter().zip(at).zip(colors) {
            if !label.as_str().is_empty() {
                out.text(
                    pos,
                    label.as_str(),
                    self.label(ctx, TextAlign::Center, Some(color)),
                );
            }
        }
    }

    fn build_range(&self, ctx: &DrawingCtx<'_>, out: &mut FrameBuilder<'_>, stroke: StrokeStyle) {
        let Some((p, q)) = self.two(ctx) else {
            return;
        };
        let r = rect_of(p, q);
        out.rect(r, self.style.fill);
        let head = ctx.px(crate::geom::Css(5.0)).0;
        let mut s = StackStr::<64>::new();
        let (from, to, label_y) = if self.shape == Shape::PriceRange {
            let x = crisp(r.x + r.w * 0.5, stroke.width);
            let (from, to) = (PointPx { x, y: p.y }, PointPx { x, y: q.y });
            let (a, b) = (self.anchors[0].price, self.anchors[1].price);
            write_signed_price(ctx, &mut s, b - a);
            if a != 0.0 {
                let _ = write!(s, " ({:+.2}%)", (b - a) / a.abs() * 100.0);
            }
            let h = ctx.line_height(ctx.font(self.style.font_size));
            let off = if q.y <= p.y { -h } else { h };
            (from, to, q.y + off)
        } else {
            let y = crisp(r.y + r.h * 0.5, stroke.width);
            let (from, to) = (PointPx { x: p.x, y }, PointPx { x: q.x, y });
            let bars = match (
                ctx.index_of_time(self.anchors[0].time),
                ctx.index_of_time(self.anchors[1].time),
            ) {
                (Some(a), Some(b)) => (b - a).round() as i64,
                _ => 0,
            };
            let _ = write!(s, "{bars} bars, ");
            write_duration(&mut s, self.anchors[1].time - self.anchors[0].time);
            let h = ctx.line_height(ctx.font(self.style.font_size));
            (from, to, r.bottom() + h)
        };
        out.line(from, to, stroke);
        // Arrow head at `to`.
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let len = dx.hypot(dy);
        if len > head {
            let (ux, uy) = (dx / len, dy / len);
            for side in [-1.0, 1.0] {
                let tip = PointPx {
                    x: to.x - head * ux + side * head * 0.6 * uy,
                    y: to.y - head * uy - side * head * 0.6 * ux,
                };
                out.line(to, tip, stroke);
            }
        }
        out.text(
            PointPx {
                x: r.x + r.w * 0.5,
                y: label_y,
            },
            s.as_str(),
            self.label(ctx, TextAlign::Center, Some(self.style.line)),
        );
    }
}

impl DrawingTool for Builtin {
    fn kind(&self) -> &'static str {
        self.kind
    }

    fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    fn anchors_mut(&mut self) -> &mut Vec<Anchor> {
        &mut self.anchors
    }

    fn anchor_count(&self) -> AnchorCount {
        AnchorCount::Fixed(self.shape.required())
    }

    fn style(&self) -> &DrawingStyle {
        &self.style
    }

    fn save(&self) -> DrawingData {
        let mut d = DrawingData::new(self.kind, self.anchors.clone());
        d.style = self.style;
        if self.shape == Shape::Text {
            d.set("text", Param::Text(self.text.clone()));
        }
        if is_fib(self.shape) {
            d.set("levels", Param::Numbers(self.levels.clone()));
        }
        if matches!(self.shape, Shape::Position { .. }) {
            if let Some(q) = self.quantity {
                d.set("quantity", Param::Number(q));
            }
            if !self.text.is_empty() {
                d.set("currency", Param::Text(self.text.clone()));
            }
        }
        d
    }

    fn finish(&mut self) {
        if matches!(self.shape, Shape::Position { .. })
            && self.anchors.len() == 2
            && let Some((_, _, s)) = self.position()
        {
            self.anchors.push(s);
        }
    }

    fn move_handle(&mut self, handle: usize, to: Anchor) {
        if !matches!(self.shape, Shape::Position { .. }) {
            if let Some(a) = self.anchors.get_mut(handle) {
                *a = to;
            }
            return;
        }
        self.finish();
        match handle {
            0 => {
                if let Some(a) = self.anchors.get_mut(0) {
                    *a = to;
                }
            }
            1 | 2 => {
                if let Some(a) = self.anchors.get_mut(handle) {
                    a.price = to.price;
                }
            }
            3 => {
                for a in self.anchors.iter_mut().skip(1) {
                    a.time = to.time;
                }
            }
            _ => {}
        }
    }

    fn build(&self, ctx: &DrawingCtx<'_>, out: &mut FrameBuilder<'_>) {
        let stroke = ctx.stroke(&self.style);
        let plot = ctx.plot();
        match self.shape {
            Shape::Trend | Shape::Ray | Shape::Extended => {
                if let Some((p, q)) = self.line_ends(ctx) {
                    out.line(p, q, stroke);
                }
            }
            Shape::HLine | Shape::HRay => {
                let Some(y) = self.anchors.first().and_then(|a| ctx.y_of(a.price)) else {
                    return;
                };
                let y = crisp(y, stroke.width);
                let x0 = if self.shape == Shape::HRay {
                    match self.point(ctx, 0) {
                        Some(p) => p.x.max(plot.x),
                        None => return,
                    }
                } else {
                    plot.x
                };
                if x0 < plot.right() {
                    out.line(PointPx { x: x0, y }, PointPx { x: plot.right(), y }, stroke);
                }
                let mut s = StackStr::<32>::new();
                ctx.write_price(&mut s, self.anchors[0].price);
                let gap = ctx.px(crate::geom::Css(LABEL_GAP)).0;
                let h = ctx.line_height(ctx.font(self.style.font_size));
                out.text(
                    PointPx {
                        x: plot.right() - gap,
                        y: y - h * 0.5 - gap * 0.5,
                    },
                    s.as_str(),
                    self.label(ctx, TextAlign::Right, None),
                );
            }
            Shape::VLine => {
                let Some(x) = self.anchors.first().and_then(|a| ctx.x_of(a.time)) else {
                    return;
                };
                let x = crisp(x, stroke.width);
                out.line(
                    PointPx { x, y: plot.y },
                    PointPx {
                        x,
                        y: plot.bottom(),
                    },
                    stroke,
                );
            }
            Shape::Channel => {
                let Some(q) = self.channel(ctx) else {
                    return;
                };
                out.polygon(q, self.style.fill);
                out.line(q[0], q[1], stroke);
                out.line(q[3], q[2], stroke);
                let mid = |a: PointPx, b: PointPx| PointPx {
                    x: (a.x + b.x) * 0.5,
                    y: (a.y + b.y) * 0.5,
                };
                let dashed = StrokeStyle {
                    dash: LineDash::Dashed,
                    ..stroke
                };
                out.line(mid(q[0], q[3]), mid(q[1], q[2]), dashed);
            }
            Shape::Rect => {
                if let Some((p, q)) = self.two(ctx) {
                    let r = rect_of(p, q);
                    out.rect(r, self.style.fill);
                    outline(out, r, stroke);
                }
            }
            Shape::Ellipse => {
                if let Some((p, q)) = self.two(ctx) {
                    let r = rect_of(p, q);
                    let n = ELLIPSE_SEGMENTS;
                    out.polygon((0..n).map(|k| ellipse_point(r, k, n)), self.style.fill);
                    out.polyline((0..=n).map(|k| ellipse_point(r, k, n)), stroke);
                }
            }
            Shape::Text => {
                let Some(p) = self.point(ctx, 0) else {
                    return;
                };
                let label = Label {
                    font: ctx.font(self.style.font_size),
                    color: self.style.text,
                    align: TextAlign::Left,
                    bg: (self.style.fill.a > 0).then(|| LabelBg {
                        color: self.style.fill,
                        padding: ctx.px(crate::geom::Css(LABEL_PADDING)),
                    }),
                };
                out.text(p, &self.text, label);
            }
            Shape::PriceRange | Shape::DateRange => self.build_range(ctx, out, stroke),
            Shape::FibRetracement | Shape::FibExtension => self.build_fib(ctx, out, stroke),
            Shape::Position { long } => self.build_position(ctx, out, stroke, long),
        }
    }

    fn hit_test(&self, ctx: &DrawingCtx<'_>, p: PointPx) -> Option<HitPart> {
        let tol = ctx.hit_tolerance();
        let plot = ctx.plot();
        let filled = self.style.fill.a > 0;
        let hit = match self.shape {
            Shape::Trend | Shape::Ray | Shape::Extended => self
                .line_ends(ctx)
                .is_some_and(|(a, b)| distance_to_segment(p, a, b) <= tol),
            Shape::HLine | Shape::HRay => {
                let x0 = if self.shape == Shape::HRay {
                    self.point(ctx, 0).map_or(f32::INFINITY, |a| a.x)
                } else {
                    plot.x
                };
                self.anchors
                    .first()
                    .and_then(|a| ctx.y_of(a.price))
                    .is_some_and(|y| (p.y - y).abs() <= tol && p.x >= x0 - tol)
            }
            Shape::VLine => self
                .anchors
                .first()
                .and_then(|a| ctx.x_of(a.time))
                .is_some_and(|x| (p.x - x).abs() <= tol),
            Shape::Channel => self.channel(ctx).is_some_and(|q| {
                distance_to_segment(p, q[0], q[1]) <= tol
                    || distance_to_segment(p, q[3], q[2]) <= tol
                    || (filled && point_in_polygon(p, &q))
            }),
            Shape::Rect => self.two(ctx).is_some_and(|(a, b)| {
                let r = rect_of(a, b);
                near_rect_border(p, r, tol) || (filled && r.contains(p))
            }),
            Shape::Ellipse => self.two(ctx).is_some_and(|(a, b)| {
                let r = rect_of(a, b);
                let (rx, ry) = ((r.w * 0.5).max(0.5), (r.h * 0.5).max(0.5));
                let (dx, dy) = (p.x - r.x - rx, p.y - r.y - ry);
                let d = (dx / rx).hypot(dy / ry);
                (d - 1.0).abs() * rx.min(ry) <= tol || (filled && d <= 1.0)
            }),
            Shape::Text => self.text_box(ctx).is_some_and(|r| r.contains(p)),
            Shape::PriceRange | Shape::DateRange => self
                .two(ctx)
                .is_some_and(|(a, b)| inflate(rect_of(a, b), tol).contains(p)),
            Shape::FibRetracement | Shape::FibExtension => {
                let ys = self
                    .levels
                    .iter()
                    .filter_map(|&l| ctx.y_of(self.fib_price(l)?));
                let (lo, hi) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
                    (lo.min(y), hi.max(y))
                });
                self.fib_x(ctx).is_some_and(|(x0, x1)| {
                    lo <= hi
                        && inflate(
                            RectPx {
                                x: x0,
                                y: lo,
                                w: x1 - x0,
                                h: hi - lo,
                            },
                            tol,
                        )
                        .contains(p)
                })
            }
            Shape::Position { .. } => self.position_geom(ctx).is_some_and(|(x0, x1, _, yt, ys)| {
                let r = RectPx {
                    x: x0,
                    y: yt.min(ys),
                    w: x1 - x0,
                    h: (yt - ys).abs(),
                };
                inflate(r, tol).contains(p)
            }),
        };
        hit.then_some(HitPart::Body)
    }

    fn handles(&self, ctx: &DrawingCtx<'_>, out: &mut Vec<PointPx>) {
        let plot = ctx.plot();
        match self.shape {
            Shape::Position { .. } => {
                if let Some((x0, x1, ye, yt, ys)) = self.position_geom(ctx) {
                    let x_entry = self.point(ctx, 0).map_or(x0, |p| p.x);
                    out.push(PointPx { x: x_entry, y: ye });
                    out.push(PointPx { x: x0, y: yt });
                    out.push(PointPx { x: x0, y: ys });
                    out.push(PointPx { x: x1, y: ye });
                }
            }
            Shape::HLine => {
                if let Some(y) = self.anchors.first().and_then(|a| ctx.y_of(a.price)) {
                    out.push(PointPx {
                        x: plot.x + plot.w * 0.5,
                        y,
                    });
                }
            }
            Shape::VLine => {
                if let Some(x) = self.anchors.first().and_then(|a| ctx.x_of(a.time)) {
                    out.push(PointPx {
                        x,
                        y: plot.y + plot.h * 0.5,
                    });
                }
            }
            _ => {
                for k in 0..self.anchors.len() {
                    if let Some(p) = self.point(ctx, k) {
                        out.push(p);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_round_trips_through_its_saved_form() {
        for kind in FIRST_KINDS {
            let mut data = DrawingData::new(kind, Vec::new());
            let tool = builtin(&data).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
            let n = tool.anchor_count().min();
            data.anchors = (0..n)
                .map(|k| Anchor {
                    time: k as i64 * 1000,
                    price: 100.0 + k as f64,
                })
                .collect();
            let mut tool = builtin(&data).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
            tool.finish();
            let saved = tool.save();
            let again = builtin(&saved).map(|t| t.save());
            assert_eq!(again.as_ref(), Ok(&saved), "{kind}");
        }
    }

    #[test]
    fn parameters_are_validated() {
        let mut d = DrawingData::new("fib_retracement", Vec::new());
        d.set("levels", Param::Numbers(vec![0.0, f64::NAN]));
        assert!(builtin(&d).is_err());
        d.set("levels", Param::Text("x".into()));
        assert!(builtin(&d).is_err());
        let mut t = DrawingData::new("text", Vec::new());
        t.set("text", Param::Number(1.0));
        assert!(builtin(&t).is_err());
        let three = vec![
            Anchor {
                time: 0,
                price: 1.0
            };
            3
        ];
        assert!(builtin(&DrawingData::new("trend_line", three)).is_err());
        assert!(builtin(&DrawingData::new("nope", Vec::new())).is_err());
    }

    #[test]
    fn positions_mirror_the_stop() {
        let anchors = vec![
            Anchor {
                time: 0,
                price: 100.0,
            },
            Anchor {
                time: 10,
                price: 110.0,
            },
        ];
        let mut p = builtin(&DrawingData::new("long_position", anchors)).unwrap_or_else(|_| {
            panic!("position");
        });
        p.finish();
        assert_eq!(
            p.anchors()[2],
            Anchor {
                time: 10,
                price: 90.0
            }
        );
        p.move_handle(
            3,
            Anchor {
                time: 20,
                price: 0.0,
            },
        );
        assert_eq!((p.anchors()[1].time, p.anchors()[2].time), (20, 20));
        p.move_handle(
            2,
            Anchor {
                time: 99,
                price: 95.0,
            },
        );
        assert_eq!(
            p.anchors()[2],
            Anchor {
                time: 20,
                price: 95.0
            }
        );
    }

    /// Boxes of the labels of `l`, and its handles as squares.
    fn boxes(l: &PositionLabels) -> ([RectPx; 3], [RectPx; 4]) {
        let at = l.layout();
        let h = l.line_height + 2.0 * l.padding;
        let label = |k: usize| RectPx {
            x: at[k].x - l.widths[k] * 0.5 - l.padding,
            y: at[k].y - h * 0.5,
            w: l.widths[k] + 2.0 * l.padding,
            h,
        };
        let handle = |x: f32, y: f32| RectPx {
            x: x - 4.5,
            y: y - 4.5,
            w: 9.0,
            h: 9.0,
        };
        (
            [label(0), label(1), label(2)],
            [
                handle(l.x0, l.entry),
                handle(l.x0, l.target),
                handle(l.x0, l.stop),
                handle(l.x1, l.entry),
            ],
        )
    }

    fn overlap(a: &RectPx, b: &RectPx) -> bool {
        const E: f32 = 0.01;
        a.x + E < b.right() && b.x + E < a.right() && a.y + E < b.bottom() && b.y + E < a.bottom()
    }

    fn position_labels(width: f32, entry: f32, target: f32, stop: f32) -> PositionLabels {
        PositionLabels {
            plot: RectPx {
                x: 0.0,
                y: 0.0,
                w: 600.0,
                h: 400.0,
            },
            x0: 200.0,
            x1: 200.0 + width,
            entry,
            target,
            stop,
            line_height: 16.0,
            padding: 3.0,
            clear: 6.0,
            widths: [108.0, 106.0, 144.0],
        }
    }

    #[test]
    fn roomy_positions_have_their_labels_inside() {
        let at = position_labels(200.0, 200.0, 100.0, 250.0).layout();
        for (p, y) in at.iter().zip([110.0, 240.0, 200.0]) {
            assert!((p.x - 300.0).abs() < 1e-4 && (p.y - y).abs() < 1e-4);
        }
    }

    /// The labels cover neither each other nor a handle, whatever the
    /// size, and stay in the plot (the ratio on the line of an entry at the
    /// plot's edge is cut off like the line).
    #[test]
    fn position_labels_never_overlap() {
        let mut checked = 0;
        for width in [1.0, 30.0, 100.0, 125.0, 140.0, 160.0, 170.0, 300.0] {
            for up in [-60.0, -20.0, 0.0, 4.0, 11.0, 18.0, 30.0, 33.0, 80.0] {
                for down in [-60.0, -18.0, 0.0, 3.0, 11.0, 25.0, 32.0, 80.0] {
                    for entry in [10.0, 40.0, 200.0, 360.0, 390.0] {
                        let l = position_labels(width, entry, entry - up, entry + down);
                        let seen = |y: &f32| (0.0..=400.0).contains(y);
                        if ![l.target, l.stop].iter().all(seen) {
                            continue;
                        }
                        checked += 1;
                        let (labels, handles) = boxes(&l);
                        let ctx = format!("{width} {entry} {up} {down}: {labels:?}");
                        for (k, a) in labels.iter().enumerate() {
                            let on_line = (a.y + a.h * 0.5 - entry).abs() < 0.01;
                            assert!(on_line || a.y >= 0.0 && a.bottom() <= 400.0, "{ctx}");
                            assert!(labels[k + 1..].iter().all(|b| !overlap(a, b)), "{ctx}");
                            assert!(handles.iter().all(|b| !overlap(a, b)), "{ctx}");
                        }
                    }
                }
            }
        }
        assert!(checked > 1000, "{checked}");
    }

    /// Tall and narrow, with room for one label above and one below.
    #[test]
    fn tall_positions_spread_their_labels() {
        for (target, stop) in [(30.0, 370.0), (40.0, 360.0), (10.0, 390.0), (30.0, 399.0)] {
            for (target, stop) in [(target, stop), (stop, target)] {
                let l = position_labels(114.0, 250.0, target, stop);
                let (labels, handles) = boxes(&l);
                for (k, a) in labels.iter().enumerate() {
                    assert!(a.y >= 0.0 && a.bottom() <= 400.0, "{labels:?}");
                    assert!(
                        labels[k + 1..]
                            .iter()
                            .chain(&handles)
                            .all(|b| !overlap(a, b)),
                        "{labels:?}"
                    );
                }
            }
        }
        // One label more than above: the ratio moves, the others stay.
        let at = position_labels(114.0, 250.0, 30.0, 330.0).layout();
        assert!(at[0].y < 30.0 && at[1].y > 330.0, "{at:?}");
    }

    #[test]
    fn stacked_position_labels_stay_in_the_plot() {
        let mut l = position_labels(30.0, 200.0, 180.0, 210.0);
        l.x0 = 580.0;
        l.x1 = 610.0;
        for (p, w) in l.layout().iter().zip(l.widths) {
            assert!(p.x + w * 0.5 + l.padding <= 600.0);
        }
    }

    #[test]
    fn positions_keep_quantity_and_currency() {
        let make = |q: Param, c: Param| {
            let mut d = DrawingData::new("short_position", Vec::new());
            d.set("quantity", q);
            d.set("currency", c);
            builtin(&d)
        };
        let text = |s: &str| Param::Text(s.into());
        let p = make(Param::Number(0.82), text("$")).unwrap_or_else(|_| panic!("position"));
        let d = p.save();
        assert_eq!(d.param("quantity"), Some(&Param::Number(0.82)));
        assert_eq!(d.param("currency"), Some(&text("$")));
        let plain = builtin(&DrawingData::new("long_position", Vec::new()))
            .unwrap_or_else(|_| panic!("position"));
        assert!(plain.save().params.is_empty());
        for q in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(make(Param::Number(q), text("$")).is_err());
        }
        assert!(make(text("1"), text("$")).is_err());
        assert!(make(Param::Number(1.0), text("123456789")).is_err());
        assert!(make(Param::Number(1.0), Param::Number(1.0)).is_err());
    }

    #[test]
    fn durations_are_short() {
        let f = |ms| {
            let mut s = StackStr::<32>::new();
            write_duration(&mut s, ms);
            s.as_str().to_owned()
        };
        assert_eq!(f(90 * 60_000), "1h 30m");
        assert_eq!(f(-3 * 86_400_000 - 4 * 3_600_000), "3d 4h");
        assert_eq!(f(45 * 60_000), "45m");
        assert_eq!(f(5_000), "5s");
    }
}
