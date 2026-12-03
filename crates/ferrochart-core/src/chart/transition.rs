//! Transitions when the data is replaced (r30): the
//! old bars morph into the new ones by time overlap while the view and the
//! price ranges move from the old to the new.
//!
//! The camera is interpolated in the logical-index space of the new data:
//! the old visible time range, mapped to new indices, is the view at
//! progress 0, and the target view (bar spacing kept, right edge time kept)
//! is the view at progress 1. Every other element (markers, drawings, price
//! lines, ticks) follows that camera through the normal frame code.
//!
//! An old element is matched with every new element its data interval
//! overlaps. Each pair is one piece: it starts as the whole old element (at
//! its old place and prices) and ends as the new element, so many old bars
//! merge into one (1m→5m), one splits into many (5m→1m), and a bar across a
//! boundary flows into both neighbours (45m→1h). Pieces are drawn with the
//! frame's ordinary rectangles and polylines, using the same
//! `transform_helpers` geometry as the backends.

use super::{Chart, SeriesEntry, volume_like};
use crate::data::{PaneId, SeriesId, TimeIndex, Timestamp};
use crate::drawing::time_of_index;

/// Logical index of `time` in `index`: as the drawings map it inside the
/// data; outside, extrapolated by the mean slot spacing. The drawings use
/// the spacing of the two end slots, which can be a millisecond apart
/// (Renko bricks of one source bar) and would put an old view millions of
/// slots away.
fn index_of_time(index: &crate::data::TimeIndex, time: crate::data::Timestamp) -> Option<f64> {
    let (first, last) = (index.first_index(), index.end_index() - 1);
    let (t0, t1) = (index.time_at(first)?, index.time_at(last)?);
    let mean = (t1 - t0) as f64 / (last - first) as f64;
    if last > first && mean > 0.0 && (time > t1 || time < t0) {
        let (edge, t) = if time > t1 { (last, t1) } else { (first, t0) };
        return Some(edge as f64 + (time - t) as f64 / mean);
    }
    crate::drawing::index_of_time(index, time)
}
use crate::frame::{
    DrawCmd, Frame, LayerId, RectInst, SeriesKind, SeriesStyle, StrokeStyle, YTransform,
};
use crate::geom::{PointPx, RectPx, Rgba, Span};
use crate::series::Store;
use crate::transform_helpers::{bar_metrics, candle, histogram, is_up, ohlc_bar, y_of_price};

/// How the old picture turns into the new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum TransitionKind {
    /// Bars merge, split and move by time overlap: switching periods or
    /// chart types.
    #[default]
    Morph,
    /// The old picture fades out while the new one fades in: switching
    /// symbols, where the prices have nothing in common.
    Fade,
}

/// A transition started by [`Chart::begin_transition`].
///
/// # Examples
///
/// ```
/// use ferrochart_core::chart::{Transition, TransitionKind};
///
/// let t = Transition::default();
/// assert_eq!((t.duration_ms, t.kind), (350.0, TransitionKind::Morph));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Transition {
    /// Duration in milliseconds; 0, negative or NaN means no transition.
    pub duration_ms: f32,
    /// How the old picture turns into the new one.
    pub kind: TransitionKind,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            duration_ms: 350.0,
            kind: TransitionKind::Morph,
        }
    }
}

/// What a series morphs as; series of the same group morph into each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// Candles, OHLC bars, Heikin-Ashi.
    Ohlc,
    /// The volume of an OHLC series.
    Volume,
    /// A histogram on its base value.
    Histogram,
    /// A straight line.
    Line,
}

/// The group of a series, `None` if it does not morph (it is drawn from the
/// new data at once, following the camera).
fn group_of(e: &SeriesEntry) -> Option<Group> {
    if e.opts.shift != 0 {
        return None;
    }
    match e.kind {
        SeriesKind::Candlestick | SeriesKind::HeikinAshi | SeriesKind::OhlcBar => Some(Group::Ohlc),
        SeriesKind::Volume => Some(Group::Volume),
        SeriesKind::Histogram if !e.volume_scale => Some(Group::Histogram),
        SeriesKind::Line if !e.opts.step && !e.volume_scale => Some(Group::Line),
        _ => None,
    }
}

/// One element of the old picture.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct OldElem {
    /// Data interval `[t0, t1)`, matched against the new elements.
    t0: Timestamp,
    t1: Timestamp,
    /// Drawn interval as times: the element's slot (or the piece's
    /// current extent after an interruption).
    c0: Timestamp,
    c1: Timestamp,
    /// Open, high, low, close; single values in all four.
    v: [f64; 4],
    body: Rgba,
    wick: Rgba,
    border: Rgba,
    alpha: f32,
    /// Where it was drawn when the picture was kept (physical px): center
    /// x and width. A fade draws the old picture there.
    x: f32,
    w: f32,
}

/// The old elements of one series.
#[derive(Clone, Copy, Debug)]
struct OldSeries {
    id: SeriesId,
    group: Group,
    start: usize,
    len: usize,
    pane: PaneId,
    kind: SeriesKind,
    volume_like: bool,
    base: f64,
    /// Price mapping when the picture was kept (for a fade).
    yt: YTransform,
    stroke: StrokeStyle,
    /// Gone from the chart and matched with no new series: fades out.
    orphan: bool,
}

/// A new series and the old one it turns out of: the same series,
/// or one removed from the same pane, matched in order.
#[derive(Clone, Copy, Debug)]
struct Link {
    new: SeriesId,
    old: usize,
    /// Different groups (candles and a line).
    cross: bool,
}

/// The old ranges of one pane, and their targets in this frame.
#[derive(Clone, Copy, Debug)]
struct OldPane {
    id: PaneId,
    /// `None` when nothing was drawn on the scale: the new range is shown
    /// at once instead of growing from a meaningless one.
    price: Option<(f64, f64)>,
    volume: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    /// Begun; starts at the next frame (the data is replaced in between).
    Armed,
    Running {
        start_ms: f64,
    },
}

/// The state of the current transition; its buffers keep their capacity.
#[derive(Debug, Default)]
pub(super) struct TransitionState {
    spec: Transition,
    phase: Phase,
    series: Vec<OldSeries>,
    elems: Vec<OldElem>,
    panes: Vec<OldPane>,
    /// Scratch for a snapshot taken while a transition runs.
    scratch: Vec<OldElem>,
    /// Times at the left and right plot edges before the change.
    t_left: Timestamp,
    t_right: Timestamp,
    /// The last bar was visible at the right edge.
    live: bool,
    /// View at progress 0, in new logical indices.
    from0: f64,
    to0: f64,
    /// Target view.
    spacing_to: f64,
    offset_to: f64,
    /// Eased progress of the current frame.
    p: f64,
    /// Linear progress of the current frame.
    raw: f32,
    /// Too many pieces: only the view and the price ranges move.
    degraded: bool,
    /// New logical indices paired in every frame: both views. Fixed for
    /// the whole transition, so a pair never changes on the way.
    span: (i64, i64),
    /// Old series of every new one, found when the transition starts.
    links: Vec<Link>,
}

impl TransitionState {
    /// A transition is begun or running.
    pub(super) fn is_active(&self) -> bool {
        self.phase != Phase::Idle
    }

    fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running { .. })
    }

    /// Pieces are drawn in this frame.
    fn draws_pieces(&self) -> bool {
        self.is_running() && !self.degraded
    }

    fn fades(&self) -> bool {
        self.spec.kind == TransitionKind::Fade
    }

    /// The old series new series `id` turns out of.
    fn link_of(&self, id: SeriesId) -> Option<usize> {
        self.links.iter().find(|l| l.new == id).map(|l| l.old)
    }

    /// A running morph can be kept as the start of the next one: every
    /// series turns into one of its own group, none fades.
    fn continuable(&self) -> bool {
        self.spec.kind == TransitionKind::Morph
            && !self.series.iter().any(|s| s.orphan)
            && !self.links.iter().any(|l| l.cross)
    }
}

/// Old and new groups that morph into each other: the same group,
/// or candles and a line (candles shrink to their closes).
fn compatible(old: Group, new: Group) -> bool {
    old == new
        || matches!(
            (old, new),
            (Group::Ohlc, Group::Line) | (Group::Line, Group::Ohlc)
        )
}

/// Cubic ease-in-out.
fn ease(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

fn lerp(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

/// `a` to `b`, with the result's alpha multiplied by `alpha`.
fn mix(a: Rgba, b: Rgba, p: f32, alpha: f32) -> Rgba {
    let ch = |x: u8, y: u8| {
        let (x, y) = (f32::from(x), f32::from(y));
        (x + (y - x) * p).round().clamp(0.0, 255.0) as u8
    };
    let a8 = f32::from(ch(a.a, b.a)) * alpha.clamp(0.0, 1.0);
    Rgba {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: a8.round().clamp(0.0, 255.0) as u8,
    }
}

/// The color one of `k` overlapping pieces is drawn in, so that together
/// they cover like `c` once (`1 − (1 − a)^(1/k)`), then faded by `alpha`.
fn shared(c: Rgba, k: f64, alpha: f32) -> Rgba {
    let a = f64::from(c.a) / 255.0;
    let one = if k > 1.0 && a < 1.0 {
        1.0 - (1.0 - a).powf(1.0 / k)
    } else {
        a
    };
    faded(
        Rgba {
            a: (one * 255.0).round().clamp(0.0, 255.0) as u8,
            ..c
        },
        alpha,
    )
}

/// `c` with its alpha multiplied by `alpha`.
fn faded(c: Rgba, alpha: f32) -> Rgba {
    mix(c, c, 0.0, alpha)
}

/// A price between `a` and `b`, in the space the scale is linear in.
fn mix_price(a: f64, b: f64, p: f64, log: bool) -> f64 {
    if log && a > 0.0 && b > 0.0 {
        (a.ln() + (b.ln() - a.ln()) * p).exp()
    } else {
        lerp(a, b, p)
    }
}

/// One element of the new data.
#[derive(Clone, Copy, Debug)]
struct NewElem {
    j: i64,
    t0: Timestamp,
    t1: Timestamp,
    v: [f64; 4],
    body: Rgba,
    wick: Rgba,
    border: Rgba,
}

/// Colors of up and down elements.
#[derive(Clone, Copy, Debug)]
struct Colors {
    up: (Rgba, Rgba, Rgba),
    down: (Rgba, Rgba, Rgba),
}

impl Colors {
    fn of(style: &SeriesStyle, group: Group) -> Self {
        match group {
            Group::Ohlc => Self {
                up: (style.up, style.up_wick, style.up_border),
                down: (style.down, style.down_wick, style.down_border),
            },
            Group::Volume => Self {
                up: (style.up, style.up, style.up),
                down: (style.down, style.down, style.down),
            },
            Group::Histogram | Group::Line => Self {
                up: (style.up, style.up, style.up),
                down: (style.up, style.up, style.up),
            },
        }
    }

    fn pick(&self, up: bool) -> (Rgba, Rgba, Rgba) {
        if up { self.up } else { self.down }
    }
}

/// Reads the elements of a series (the source series for a volume).
struct Source<'a> {
    store: &'a Store,
    index: &'a TimeIndex,
    group: Group,
    colors: Colors,
}

impl Source<'_> {
    fn elem(&self, j: i64) -> Option<NewElem> {
        let bar = self.store.bar_at(j)?;
        let v = if self.group == Group::Volume {
            [self.store.volume_at(j)?; 4]
        } else {
            bar
        };
        let t0 = self.index.time_at(j)?;
        let t1 = time_of_index(self.index, j as f64 + 1.0)?.max(t0 + 1);
        let (body, wick, border) = self.colors.pick(is_up(bar[0], bar[3]));
        Some(NewElem {
            j,
            t0,
            t1,
            v,
            body,
            wick,
            border,
        })
    }

    fn old(&self, j: i64) -> Option<OldElem> {
        let e = self.elem(j)?;
        let c0 = time_of_index(self.index, j as f64 - 0.5)?;
        let c1 = time_of_index(self.index, j as f64 + 0.5)?;
        Some(OldElem {
            t0: e.t0,
            t1: e.t1,
            c0,
            c1: c1.max(c0 + 1),
            v: e.v,
            body: e.body,
            wick: e.wick,
            border: e.border,
            alpha: 1.0,
            x: 0.0,
            w: 0.0,
        })
    }
}

/// Where the elements of `e` are read from (the source series for a
/// volume).
fn source<'a>(
    series: &'a [SeriesEntry],
    index: &'a TimeIndex,
    e: &'a SeriesEntry,
    group: Group,
    style: &SeriesStyle,
) -> Option<Source<'a>> {
    let store = if group == Group::Volume {
        let src = e
            .opts
            .source
            .and_then(|s| series.iter().find(|x| x.id == s))?;
        if !src.store.has_volume() {
            return None;
        }
        &src.store
    } else {
        &e.store
    };
    Some(Source {
        store,
        index,
        group,
        colors: Colors::of(style, group),
    })
}

/// A pair of the morph: both (the old element becomes part of the new),
/// only new (it grows), or only old (it shrinks and fades).
#[derive(Clone, Copy, Debug)]
enum Pair {
    /// With the number of new elements the old one becomes, and of old
    /// elements the new one is made of: where pieces overlap, each one is
    /// drawn lighter so that translucent colors do not add up.
    Both {
        old: OldElem,
        new: NewElem,
        n_old: u32,
        n_new: u32,
    },
    /// `outside`: beyond the old elements, so off the plot at the start; it
    /// is there at once, sliding in with the camera, instead of growing.
    Grow {
        new: NewElem,
        outside: bool,
    },
    Fade(OldElem),
}

/// Calls `f` for every pair of the old elements (sorted by time) and the new
/// elements of `span`, in time order. Allocates nothing.
fn pairs(
    old: &[OldElem],
    elem: impl Fn(i64) -> Option<NewElem>,
    span: (i64, i64),
    mut f: impl FnMut(Pair),
) {
    let n = old.len();
    let (first_t, last_t) = match (old.first(), old.last()) {
        (Some(a), Some(b)) => (a.t0, b.t1),
        _ => (i64::MAX, i64::MIN),
    };
    // New elements overlapping old element `o`, around `j` (which does).
    let new_count = |o: &OldElem, j: i64| -> u32 {
        let mut c = 1;
        let mut k = j - 1;
        while k >= span.0 {
            match elem(k) {
                Some(e) if e.t1 > o.t0 => c += 1,
                Some(_) => break,
                None => {}
            }
            k -= 1;
        }
        let mut k = j + 1;
        while k < span.1 {
            match elem(k) {
                Some(e) if e.t0 < o.t1 => c += 1,
                Some(_) => break,
                None => {}
            }
            k += 1;
        }
        c
    };
    let mut i = 0;
    // Old elements below `seen` were matched or faded.
    let mut seen = 0;
    for j in span.0..span.1 {
        let Some(ne) = elem(j) else { continue };
        while i < n && old[i].t1 <= ne.t0 {
            if i >= seen {
                f(Pair::Fade(old[i]));
                seen = i + 1;
            }
            i += 1;
        }
        let mut n_new = 0;
        let mut m = i;
        while m < n && old[m].t0 < ne.t1 {
            if old[m].t1 > ne.t0 {
                n_new += 1;
            }
            m += 1;
        }
        let mut m = i;
        while m < n && old[m].t0 < ne.t1 {
            if old[m].t1 > ne.t0 {
                let n_old = new_count(&old[m], j);
                f(Pair::Both {
                    old: old[m],
                    new: ne,
                    n_old,
                    n_new,
                });
                seen = seen.max(m + 1);
            }
            m += 1;
        }
        if n_new == 0 {
            let outside = ne.t1 <= first_t || ne.t0 >= last_t;
            f(Pair::Grow { new: ne, outside });
        }
    }
    for o in &old[seen.max(i).min(n)..] {
        f(Pair::Fade(*o));
    }
}

/// The values a new element grows from, or an old one shrinks to.
fn collapsed(group: Group, v: [f64; 4], base: f64) -> [f64; 4] {
    match group {
        Group::Ohlc | Group::Line => [v[3]; 4],
        Group::Volume => [0.0; 4],
        Group::Histogram => [base; 4],
    }
}

/// The geometry of a pair at progress `p`, in logical-index space and
/// price space: `(left, right, values, colors (body, wick, border), alpha)`.
#[derive(Clone, Copy, Debug)]
struct PieceAt {
    l: f64,
    r: f64,
    v0: [f64; 4],
    v1: [f64; 4],
    body: Rgba,
    wick: Rgba,
    border: Rgba,
    alpha: f32,
    /// How many pieces cover this one's place (fractional on the way).
    overlap: f64,
    /// Data interval the piece belongs to after this transition.
    t0: Timestamp,
    t1: Timestamp,
}

fn piece_at(pair: Pair, index: &TimeIndex, group: Group, base: f64, p: f64) -> Option<PieceAt> {
    let pf = p as f32;
    let old_span = |o: &OldElem| -> Option<(f64, f64)> {
        Some((index_of_time(index, o.c0)?, index_of_time(index, o.c1)?))
    };
    let new_span = |n: &NewElem| (n.j as f64 - 0.5, n.j as f64 + 0.5);
    let mut overlap = 1.0;
    let (s, e, v0, v1, colors, alpha, t) = match pair {
        Pair::Both {
            old: o,
            new: n,
            n_old,
            n_new,
        } => {
            overlap = lerp(f64::from(n_old), f64::from(n_new), p);
            (
                old_span(&o)?,
                new_span(&n),
                o.v,
                n.v,
                (
                    mix(o.body, n.body, pf, 1.0),
                    mix(o.wick, n.wick, pf, 1.0),
                    mix(o.border, n.border, pf, 1.0),
                ),
                o.alpha + (1.0 - o.alpha) * pf,
                (n.t0, n.t1),
            )
        }
        Pair::Grow { new: n, outside } => (
            new_span(&n),
            new_span(&n),
            // Prices are on a similar scale before and after; volumes and
            // histograms are not (a 5m volume is five 1m ones), so those
            // grow from their base as they slide in.
            if outside && group == Group::Ohlc {
                n.v
            } else {
                collapsed(group, n.v, base)
            },
            n.v,
            (n.body, n.wick, n.border),
            if outside { 1.0 } else { pf },
            (n.t0, n.t1),
        ),
        Pair::Fade(o) => {
            let s = old_span(&o)?;
            (
                s,
                s,
                o.v,
                collapsed(group, o.v, base),
                (o.body, o.wick, o.border),
                o.alpha * (1.0 - pf),
                (o.t0, o.t1),
            )
        }
    };
    Some(PieceAt {
        l: lerp(s.0, e.0, p),
        r: lerp(s.1, e.1, p),
        v0,
        v1,
        body: colors.0,
        wick: colors.1,
        border: colors.2,
        alpha,
        overlap,
        t0: t.0,
        t1: t.1,
    })
}

/// Value of a sorted single-value series at time `t`, interpolated; `None`
/// outside it.
fn old_value_at(old: &[OldElem], t: Timestamp) -> Option<f64> {
    let k = old.partition_point(|o| o.t0 <= t);
    if k == 0 {
        return None;
    }
    let a = old[k - 1];
    if a.t0 == t || k == old.len() {
        return (a.t0 == t).then_some(a.v[3]);
    }
    let b = old[k];
    let w = (t - a.t0) as f64 / (b.t0 - a.t0) as f64;
    Some(lerp(a.v[3], b.v[3], w))
}

/// Value of the new series at fractional logical index `x`, interpolated.
fn new_value_at(store: &Store, x: f64) -> Option<f64> {
    let j = x.floor() as i64;
    let a = store.bar_at(j)?[3];
    let w = x - j as f64;
    if w <= 1e-9 {
        return Some(a);
    }
    let b = store.bar_at(j + 1)?[3];
    Some(lerp(a, b, w))
}

impl Chart {
    /// Starts a transition: the picture as it is now is kept, and the
    /// data replaced from now until the next [`build_frame`](Self::build_frame)
    /// (series data, series added or removed, indicators) turns into it
    /// over `t.duration_ms`. Bars merge, split and move by time overlap; the
    /// view keeps the bar spacing and the time at the right edge (or stays
    /// at the last bar); the price ranges move to their new values.
    ///
    /// Called during a transition, the picture of that moment is the new
    /// start, so quick successive switches stay continuous. A duration of
    /// 0, negative or NaN ends the running transition and starts none; so
    /// does a chart that has not built a frame yet. Panning, zooming, keys
    /// and double clicks end the transition first.
    ///
    /// # Examples
    ///
    /// ```
    /// use ferrochart_core::{Chart, ChartOptions};
    /// use ferrochart_core::chart::{SeriesData, SeriesOptions, Transition};
    /// use ferrochart_core::frame::SeriesKind;
    /// use ferrochart_core::geom::SizeCss;
    /// use ferrochart_core::testing::{random_walk, MonoMeasurer};
    ///
    /// let mut chart = Chart::new(ChartOptions::default());
    /// chart.resize(SizeCss { w: 800.0, h: 450.0 }, 1.0);
    /// let s = chart.add_series(chart.main_pane(), SeriesKind::Candlestick, SeriesOptions::default())?;
    /// chart.set_data(s, SeriesData::Ohlc(random_walk(1, 500, 0, 60_000)?))?; // 1m
    /// chart.build_frame(0.0, &MonoMeasurer);
    ///
    /// chart.begin_transition(Transition::default());
    /// chart.set_data(s, SeriesData::Ohlc(random_walk(1, 100, 0, 300_000)?))?; // 5m
    /// chart.build_frame(16.0, &MonoMeasurer);
    /// assert!(chart.is_animating());
    /// chart.build_frame(16.0 + 350.0, &MonoMeasurer);
    /// assert!(!chart.is_animating());
    /// # Ok::<(), ferrochart_core::Error>(())
    /// ```
    pub fn begin_transition(&mut self, t: Transition) {
        if !(t.duration_ms > 0.0 && t.duration_ms.is_finite()) || self.time_scale.width() <= 0.0 {
            self.finish_transition();
            return;
        }
        match self.transition.phase {
            // Begun again before a frame: the picture on screen is still the
            // one kept.
            Phase::Armed => {}
            Phase::Running { .. } if !self.transition.degraded && self.transition.continuable() => {
                self.snapshot_current();
            }
            Phase::Running { .. } => {
                self.end_transition();
                self.snapshot_fresh();
            }
            Phase::Idle => self.snapshot_fresh(),
        }
        self.transition.spec = t;
        self.transition.phase = Phase::Armed;
        self.transition.raw = 0.0;
        self.transition.p = 0.0;
        self.invalidation = self.invalidation.max(crate::frame::Invalidation::Light);
    }

    /// Ends the transition at once, at its final picture; does nothing if
    /// none is running.
    pub fn finish_transition(&mut self) {
        match self.transition.phase {
            Phase::Idle => return,
            Phase::Armed => {
                if !self.start_transition() {
                    self.transition.phase = Phase::Idle;
                    return;
                }
            }
            Phase::Running { .. } => {}
        }
        self.end_transition();
    }

    /// A transition is begun or running.
    pub(crate) fn transition_active(&self) -> bool {
        self.transition.is_active()
    }

    /// A smoothed price scale has not reached its target yet.
    pub(crate) fn panes_settling(&self) -> bool {
        self.panes
            .iter()
            .any(|p| p.price_scale.settling() || p.volume_scale.settling())
    }

    /// Linear progress of the transition (0 to 1, before easing); `None`
    /// when there is none.
    pub fn transition_progress(&self) -> Option<f32> {
        match self.transition.phase {
            Phase::Idle => None,
            Phase::Armed => Some(0.0),
            Phase::Running { .. } => Some(self.transition.raw),
        }
    }

    /// The old elements of all morphing series and the camera, as they are
    /// now (no transition running).
    fn snapshot_fresh(&mut self) {
        let (from, to) = self.time_scale.visible_range();
        let w = (to - from).max(1.0);
        let span = (
            ((from - w).floor() as i64).max(self.time_index.first_index()),
            ((to + w).ceil() as i64 + 1).min(self.time_index.end_index()),
        );
        let st = &mut self.transition;
        st.series.clear();
        st.elems.clear();
        st.panes.clear();
        st.t_left = time_of_index(&self.time_index, from).unwrap_or(0);
        st.t_right = time_of_index(&self.time_index, to).unwrap_or(0);
        st.live = self.time_scale.right_offset() >= -0.5;
        let spacing = self.time_scale.bar_spacing() as f32;
        for k in 0..self.series.len() {
            let Some(group) = group_of(&self.series[k]) else {
                continue;
            };
            let style = self.style_of(&self.series[k]);
            let e = &self.series[k];
            let Some((yt, plot)) = self.series_yt(e) else {
                continue;
            };
            let Some(src) = source(&self.series, &self.time_index, e, group, &style) else {
                continue;
            };
            let st = &mut self.transition;
            let start = st.elems.len();
            for j in span.0..span.1 {
                if let Some(mut o) = src.old(j) {
                    o.x = (f64::from(plot.x) + self.time_scale.index_to_x_f64(j as f64)) as f32;
                    o.w = spacing;
                    st.elems.push(o);
                }
            }
            st.series.push(OldSeries {
                id: e.id,
                group,
                start,
                len: st.elems.len() - start,
                pane: e.pane,
                kind: e.kind,
                volume_like: volume_like(e),
                base: e.opts.base_value,
                yt,
                stroke: stroke_of(&style),
                orphan: false,
            });
        }
        self.transition.links.clear();
        self.snapshot_panes();
        let limit = 4.0 * self.time_scale.width();
        self.transition.degraded = self.transition.elems.len() as f64 > limit;
    }

    /// The old elements as the pieces of the running transition are drawn
    /// now; series that do not morph are taken as they are.
    fn snapshot_current(&mut self) {
        let (from, to) = self.time_scale.visible_range();
        let span = self.transition.span;
        let p = self.transition.p;
        let mut scratch = core::mem::take(&mut self.transition.scratch);
        scratch.clear();
        let series = core::mem::take(&mut self.transition.series);
        let mut next = Vec::with_capacity(series.len() + 1);
        let spacing = self.time_scale.bar_spacing();
        for k in 0..self.series.len() {
            let Some(group) = group_of(&self.series[k]) else {
                continue;
            };
            let style = self.style_of(&self.series[k]);
            let log = self.pane_is_log(self.series[k].pane);
            let e = &self.series[k];
            let Some((yt, plot)) = self.series_yt(e) else {
                continue;
            };
            let Some(src) = source(&self.series, &self.time_index, e, group, &style) else {
                continue;
            };
            let base = e.opts.base_value;
            let start = scratch.len();
            let ts = &self.time_scale;
            let x_of = |idx: f64| (f64::from(plot.x) + ts.index_to_x_f64(idx)) as f32;
            let linked = self
                .transition
                .link_of(e.id)
                .and_then(|o| series.get(o))
                .filter(|os| os.group == group);
            match linked {
                Some(os) => {
                    let old = &self.transition.elems[os.start..os.start + os.len];
                    let index = &self.time_index;
                    pairs(
                        old,
                        |j| src.elem(j),
                        span,
                        |pair| {
                            let Some(pc) = piece_at(pair, index, group, base, p) else {
                                return;
                            };
                            let (Some(c0), Some(c1)) =
                                (time_of_index(index, pc.l), time_of_index(index, pc.r))
                            else {
                                return;
                            };
                            let mut v = [0.0; 4];
                            for (n, x) in v.iter_mut().enumerate() {
                                *x = mix_price(pc.v0[n], pc.v1[n], p, log);
                            }
                            scratch.push(OldElem {
                                t0: pc.t0,
                                t1: pc.t1,
                                c0,
                                c1: c1.max(c0 + 1),
                                v,
                                body: pc.body,
                                wick: pc.wick,
                                border: pc.border,
                                alpha: pc.alpha,
                                x: x_of((pc.l + pc.r) * 0.5),
                                w: ((pc.r - pc.l) * spacing) as f32,
                            });
                        },
                    );
                }
                None => {
                    for j in span.0..span.1 {
                        if let Some(mut o) = src.old(j) {
                            o.x = x_of(j as f64);
                            o.w = spacing as f32;
                            scratch.push(o);
                        }
                    }
                }
            }
            // Pieces of one new element share its data interval; keep the
            // order by time for the next matching.
            scratch[start..].sort_by_key(|o| (o.t0, o.c0));
            next.push(OldSeries {
                id: e.id,
                group,
                start,
                len: scratch.len() - start,
                pane: e.pane,
                kind: e.kind,
                volume_like: volume_like(e),
                base,
                yt,
                stroke: stroke_of(&style),
                orphan: false,
            });
        }
        let st = &mut self.transition;
        core::mem::swap(&mut st.elems, &mut scratch);
        st.scratch = scratch;
        st.series = next;
        st.links.clear();
        st.t_left = time_of_index(&self.time_index, from).unwrap_or(0);
        st.t_right = time_of_index(&self.time_index, to).unwrap_or(0);
        st.live = st.offset_to >= -0.5;
        self.transition.phase = Phase::Idle;
        self.snapshot_panes();
        let limit = 4.0 * self.time_scale.width();
        self.transition.degraded = self.transition.elems.len() as f64 > limit;
    }

    fn snapshot_panes(&mut self) {
        self.transition.panes.clear();
        for pane in &self.panes {
            // A volume series reads its parent's volume column: its own
            // store is empty.
            let drawn = |volume: bool| {
                self.series.iter().any(|e| {
                    e.pane == pane.id
                        && volume_like(e) == volume
                        && (e.kind == SeriesKind::Volume || !e.store.is_empty())
                })
            };
            self.transition.panes.push(OldPane {
                id: pane.id,
                price: drawn(false).then(|| pane.price_scale.range()),
                volume: drawn(true).then(|| pane.volume_scale.range()),
            });
        }
    }

    fn pane_is_log(&self, pane: PaneId) -> bool {
        self.panes.iter().find(|p| p.id == pane).is_some_and(|p| {
            p.price_scale.mode() == crate::price_scale::PriceScaleMode::Logarithmic
        })
    }

    /// Price mapping and plot of series `e`, as `emit_one` computes them.
    fn series_yt(&self, e: &SeriesEntry) -> Option<(YTransform, RectPx)> {
        let pane = self.panes.iter().find(|p| p.id == e.pane)?;
        let plot = pane.plot;
        let (top, height) = (f64::from(plot.y), f64::from(plot.h));
        let yt = if volume_like(e) {
            self.volume_yt(pane, top, height)
        } else {
            pane.price_scale.series_transform(top, height, e.norm?)
        };
        Some((yt, plot))
    }

    /// The volume mapping of a pane: its own scale beside prices, the
    /// price scale alone.
    fn volume_yt(&self, pane: &crate::pane::Pane, top: f64, height: f64) -> YTransform {
        let has_price = self
            .series
            .iter()
            .any(|x| x.pane == pane.id && !volume_like(x) && !x.store.is_empty());
        if has_price {
            pane.volume_scale.transform(top, height)
        } else {
            pane.price_scale.transform(top, height)
        }
    }

    /// Matches the new series with the old ones: the same series
    /// first, then series removed from the same pane in order, of the same
    /// group before candles and lines across.
    fn link_series(&mut self) {
        let st = &mut self.transition;
        st.links.clear();
        for os in &mut st.series {
            os.orphan = false;
        }
        let mut taken = vec![false; st.series.len()];
        let mut open = Vec::new();
        for e in &self.series {
            let Some(group) = group_of(e) else { continue };
            match st.series.iter().position(|o| o.id == e.id) {
                Some(o) if st.series[o].group == group => {
                    taken[o] = true;
                    st.links.push(Link {
                        new: e.id,
                        old: o,
                        cross: false,
                    });
                }
                Some(o) => taken[o] = true,
                None => open.push((e.id, e.pane, group)),
            }
        }
        let gone: Vec<bool> = st
            .series
            .iter()
            .map(|o| !self.series.iter().any(|e| e.id == o.id))
            .collect();
        for same in [true, false] {
            for &(id, pane, group) in &open {
                if st.links.iter().any(|l| l.new == id) {
                    continue;
                }
                let found = (0..st.series.len()).find(|&o| {
                    let os = &st.series[o];
                    !taken[o]
                        && gone[o]
                        && os.pane == pane
                        && if same {
                            os.group == group
                        } else {
                            compatible(os.group, group)
                        }
                });
                if let Some(o) = found {
                    taken[o] = true;
                    st.links.push(Link {
                        new: id,
                        old: o,
                        cross: st.series[o].group != group,
                    });
                }
            }
        }
        for (o, os) in st.series.iter_mut().enumerate() {
            os.orphan = gone[o] && !taken[o];
        }
    }

    /// Advances the transition to `now_ms` (called by `build_frame`).
    pub(super) fn step_transition(&mut self, now_ms: f64) {
        match self.transition.phase {
            Phase::Idle => {}
            Phase::Armed => {
                if self.start_transition() {
                    self.transition.phase = Phase::Running { start_ms: now_ms };
                    self.transition.raw = 0.0;
                    self.transition.p = 0.0;
                } else {
                    self.transition.phase = Phase::Idle;
                }
            }
            Phase::Running { start_ms } => {
                let d = f64::from(self.transition.spec.duration_ms);
                let raw = ((now_ms - start_ms) / d).max(0.0);
                if raw >= 1.0 || !raw.is_finite() {
                    self.end_transition();
                } else {
                    self.transition.raw = raw as f32;
                    self.transition.p = ease(raw);
                }
            }
        }
    }

    /// Computes the views at progress 0 and 1 from the new data; `false` if
    /// there is nothing to move between.
    fn start_transition(&mut self) -> bool {
        self.link_series();
        if self.transition.fades() {
            return self.start_fade();
        }
        let index = &self.time_index;
        let (Some(from0), Some(to0)) = (
            index_of_time(index, self.transition.t_left),
            index_of_time(index, self.transition.t_right),
        ) else {
            return false;
        };
        if !(to0 > from0 && from0.is_finite() && to0.is_finite()) {
            return false;
        }
        let mut target = self.time_scale.clone();
        if !self.transition.live
            && let Some(right) = index_of_time(index, self.transition.t_right)
        {
            target.set_right_offset(right - target.last() as f64 - 0.5);
        }
        let (first, end) = (index.first_index(), index.end_index());
        let st = &mut self.transition;
        st.from0 = from0;
        st.to0 = to0;
        st.spacing_to = target.bar_spacing();
        st.offset_to = target.right_offset();
        let width = self.time_scale.width();
        let to_t = target.last() as f64 + st.offset_to + 0.5;
        let from_t = to_t - width / st.spacing_to;
        let (lo, hi) = (from0.min(from_t).floor(), to0.max(to_t).ceil());
        st.span = (
            (lo as i64).saturating_sub(1).max(first),
            (hi as i64).saturating_add(2).min(end),
        );
        if !st.degraded {
            // Upper bound of the pieces: every old element and every new
            // element between both views, three rectangles each.
            let groups = st.series.len().max(1) as f64;
            let new = ((st.span.1 - st.span.0).max(0) as f64 + 4.0) * groups;
            let total = st.elems.len() as f64 + new;
            if total > 4.0 * width {
                st.degraded = true;
            } else {
                let n = total as usize;
                self.frame.pools.rects.reserve(n * 3);
                self.frame.pools.points.reserve(n * 2);
            }
        }
        true
    }

    /// A fade keeps the new view as it is: only the span of new elements
    /// and the buffers are set up.
    fn start_fade(&mut self) -> bool {
        if self.time_index.is_empty() && self.transition.elems.is_empty() {
            return false;
        }
        let (from, to) = self.time_scale.visible_range();
        let (first, end) = (self.time_index.first_index(), self.time_index.end_index());
        let width = self.time_scale.width();
        let st = &mut self.transition;
        st.spacing_to = self.time_scale.bar_spacing();
        st.offset_to = self.time_scale.right_offset();
        st.span = (
            (from.floor() as i64).saturating_sub(1).max(first),
            (to.ceil() as i64).saturating_add(2).min(end),
        );
        let groups = st.series.len().max(1) as f64;
        let total = st.elems.len() as f64 + ((st.span.1 - st.span.0).max(0) as f64 + 4.0) * groups;
        if total > 4.0 * width {
            st.degraded = true;
        } else if !st.degraded {
            let n = total as usize;
            self.frame.pools.rects.reserve(n * 3);
            self.frame.pools.points.reserve(n * 2);
        }
        true
    }

    fn end_transition(&mut self) {
        let was_running = self.transition.is_running();
        self.transition.phase = Phase::Idle;
        self.transition.raw = 1.0;
        self.transition.p = 1.0;
        if was_running && !self.transition.fades() {
            let (spacing, offset) = (self.transition.spacing_to, self.transition.offset_to);
            self.time_scale.set_bar_spacing(spacing);
            self.time_scale.set_right_offset(offset);
        }
        self.invalidation = self.invalidation.max(crate::frame::Invalidation::Light);
    }

    /// Puts the time scale at the camera of the current progress (for the
    /// current plot width).
    pub(super) fn apply_transition_camera(&mut self) {
        if !self.transition.is_running() || self.transition.fades() {
            return;
        }
        let st = &self.transition;
        let ts = &mut self.time_scale;
        let width = ts.width();
        if width <= 0.0 || st.spacing_to <= 0.0 {
            return;
        }
        let to_t = ts.last() as f64 + st.offset_to + 0.5;
        let from_t = to_t - width / st.spacing_to;
        // The right edge moves evenly, the width zooms by a constant
        // factor per step (an even zoom to the eye).
        let to = lerp(st.to0, to_t, st.p);
        let (w0, w1) = (st.to0 - st.from0, to_t - from_t);
        let w = if w0 > 0.0 && w1 > 0.0 {
            w0 * (w1 / w0).powf(st.p)
        } else {
            lerp(w0, w1, st.p)
        };
        ts.set_raw_span(to - w, to);
    }

    /// Auto-scaling during a transition: the targets come from the target
    /// view, the shown ranges move from the old ranges to them.
    pub(super) fn autoscale_for_frame(&mut self) {
        if !self.transition.is_running() || self.transition.fades() {
            self.autoscale();
            return;
        }
        self.apply_transition_camera();
        let camera = (
            self.time_scale.bar_spacing(),
            self.time_scale.right_offset(),
        );
        self.time_scale
            .set_raw(self.transition.spacing_to, self.transition.offset_to);
        self.autoscale();
        self.time_scale.set_raw(camera.0, camera.1);
        let p = self.transition.p;
        for pane in &mut self.panes {
            let Some(old) = self.transition.panes.iter().find(|o| o.id == pane.id) else {
                continue;
            };
            if let Some(from) = old.price
                && pane.price_scale.auto_scale()
            {
                let to = pane.price_scale.target();
                pane.price_scale.blend(from, to, p);
            }
            if let Some(from) = old.volume
                && pane.volume_scale.auto_scale()
            {
                let to = pane.volume_scale.target();
                pane.volume_scale.blend(from, to, p);
            }
        }
    }

    /// Draws series `k` of pane `i` as pieces; `false` if it is drawn as
    /// usual in this frame.
    pub(super) fn emit_morph(&mut self, i: usize, k: usize) -> bool {
        if !self.transition.draws_pieces() {
            return false;
        }
        let (Some(pane), Some(e)) = (self.panes.get(i), self.series.get(k)) else {
            return false;
        };
        let Some(group) = group_of(e) else {
            return false;
        };
        let plot = pane.plot;
        // A relative scale without a base for this series: nothing to draw.
        let Some((yt, _)) = self.series_yt(e) else {
            return true;
        };
        let style = self.style_of(e);
        let Some(src) = source(&self.series, &self.time_index, e, group, &style) else {
            return false;
        };
        let spacing = self.time_scale.bar_spacing();
        // Pieces off the plot are paired (so pairs stay the same on the
        // way) but not drawn.
        let margin = 2.0 * spacing as f32 + 64.0;
        let painter = Painter {
            group,
            kind: e.kind,
            base: if group == Group::Volume {
                0.0
            } else {
                e.opts.base_value
            },
            yt,
            stroke: stroke_of(&style),
            clip: (plot.x - margin, plot.x + plot.w + margin),
        };
        let st = &self.transition;
        let link = st.link_of(e.id);
        let old = link.and_then(|o| {
            let os = st.series.get(o)?;
            Some((*os, st.elems.get(os.start..os.start + os.len)?))
        });
        let span = st.span;
        let ts = &self.time_scale;
        let x_of = |idx: f64| (f64::from(plot.x) + ts.index_to_x_f64(idx)) as f32;
        let p = st.p;
        let pf = p as f32;
        let index = &self.time_index;
        let frame = &mut self.frame;
        let view = View {
            index,
            span,
            spacing,
            x_of: &x_of,
        };
        match old {
            // A fade: the old picture fades out where it was, the new one
            // fades in.
            Some((os, elems)) if st.fades() => {
                draw_old_fixed(frame, &os, elems, 1.0 - pf);
                draw_new(frame, &painter, &src, &view, pf, false);
            }
            // A new series with nothing to turn out of fades in.
            None => draw_new(frame, &painter, &src, &view, pf, false),
            // Candles ↔ line: the old one shrinks to its closes and fades,
            // the new one grows out of them.
            Some((os, elems)) if os.group != group => {
                draw_old_follow(frame, &os, elems, &painter.yt, &view, p);
                draw_new(frame, &painter, &src, &view, pf, true);
            }
            Some((_, elems)) if group == Group::Line => {
                emit_line(
                    frame,
                    elems,
                    &src,
                    span,
                    index,
                    &yt,
                    painter.stroke,
                    pf,
                    x_of,
                );
            }
            Some((_, elems)) => {
                let y_base = y_of_price(&yt, painter.base);
                let base = e.opts.base_value;
                pairs(
                    elems,
                    |j| src.elem(j),
                    span,
                    |pair| {
                        let Some(pc) = piece_at(pair, index, group, base, p) else {
                            return;
                        };
                        if pc.r <= pc.l {
                            return;
                        }
                        let mut ys = [0.0f32; 4];
                        for (n, y) in ys.iter_mut().enumerate() {
                            let (a, b) = (y_of_price(&yt, pc.v0[n]), y_of_price(&yt, pc.v1[n]));
                            *y = a + (b - a) * pf;
                        }
                        painter.piece(
                            frame,
                            x_of((pc.l + pc.r) * 0.5),
                            ((pc.r - pc.l) * spacing) as f32,
                            ys,
                            y_base,
                            (pc.body, pc.wick, pc.border),
                            pc.overlap,
                            pc.alpha,
                        );
                    },
                );
            }
        }
        true
    }

    /// The old series of pane `i` that nothing turns into: they shrink and
    /// fade (or, in a fade, fade where they were).
    pub(super) fn emit_orphans(&mut self, i: usize) {
        let st = &self.transition;
        if !st.draws_pieces() || !st.series.iter().any(|s| s.orphan) {
            return;
        }
        let Some(pane) = self.panes.get(i) else {
            return;
        };
        let plot = pane.plot;
        let (top, height) = (f64::from(plot.y), f64::from(plot.h));
        let price_yt = pane.price_scale.transform(top, height);
        let volume_yt = self.volume_yt(pane, top, height);
        let ts = &self.time_scale;
        let x_of = |idx: f64| (f64::from(plot.x) + ts.index_to_x_f64(idx)) as f32;
        let view = View {
            index: &self.time_index,
            span: st.span,
            spacing: ts.bar_spacing(),
            x_of: &x_of,
        };
        let p = st.p;
        let frame = &mut self.frame;
        for os in st.series.iter().filter(|s| s.orphan && s.pane == pane.id) {
            let Some(elems) = st.elems.get(os.start..os.start + os.len) else {
                continue;
            };
            if st.fades() {
                draw_old_fixed(frame, os, elems, 1.0 - p as f32);
            } else {
                let yt = if os.volume_like {
                    &volume_yt
                } else {
                    &price_yt
                };
                draw_old_follow(frame, os, elems, yt, &view, p);
            }
        }
    }
}

/// The line of a series' style.
fn stroke_of(style: &SeriesStyle) -> StrokeStyle {
    StrokeStyle {
        width: style.line_width,
        color: style.up,
        dash: style.line_dash,
    }
}

/// The camera of the current frame, in the new data's logical indices.
struct View<'a> {
    index: &'a TimeIndex,
    span: (i64, i64),
    spacing: f64,
    x_of: &'a dyn Fn(f64) -> f32,
}

/// How the pieces of one series are drawn.
struct Painter {
    group: Group,
    kind: SeriesKind,
    /// Base value bars stand on (0 for volume).
    base: f64,
    yt: YTransform,
    stroke: StrokeStyle,
    /// Pieces whose center is outside `(left, right)` are not drawn.
    clip: (f32, f32),
}

impl Painter {
    /// One piece at center `xc`, `w` wide, prices at `ys`, with the
    /// geometry of `transform_helpers` (as the backends draw the bars).
    #[allow(clippy::too_many_arguments)]
    fn piece(
        &self,
        frame: &mut Frame,
        xc: f32,
        w: f32,
        ys: [f32; 4],
        y_base: f32,
        colors: (Rgba, Rgba, Rgba),
        overlap: f64,
        alpha: f32,
    ) {
        if alpha <= 0.0
            || w.is_nan()
            || w <= 0.0
            || !(self.clip.0..=self.clip.1).contains(&xc)
            || ys.iter().any(|y| !y.is_finite())
            || !y_base.is_finite()
        {
            return;
        }
        let m = bar_metrics(w);
        let body = shared(colors.0, overlap, alpha);
        let rect = |frame: &mut Frame, rect: RectPx, color: Rgba| {
            if rect.w > 0.0 && rect.h > 0.0 && color.a > 0 {
                frame.push_rect(LayerId::Main, RectInst { rect, color });
            }
        };
        match (self.group, self.kind) {
            (Group::Ohlc, SeriesKind::OhlcBar) => {
                for r in ohlc_bar(xc, m, ys).into_iter().flatten() {
                    rect(frame, r, body);
                }
            }
            (Group::Ohlc, _) => {
                let g = candle(xc, m, ys);
                rect(frame, g.wick, shared(colors.1, overlap, alpha));
                if let Some(b) = g.body {
                    if m.show_border && colors.2 != colors.0 {
                        rect(frame, b, shared(colors.2, overlap, alpha));
                        let inner = RectPx {
                            x: b.x + 1.0,
                            y: b.y + 1.0,
                            w: b.w - 2.0,
                            h: b.h - 2.0,
                        };
                        rect(frame, inner, body);
                    } else {
                        rect(frame, b, body);
                    }
                }
            }
            _ => rect(frame, histogram(xc, m, ys[3], y_base), body),
        }
    }
}

/// The new elements of `view.span` fading in (alpha `p`); with `grow`
/// candles also grow out of their closes (and bars out of their base).
fn draw_new(
    frame: &mut Frame,
    pt: &Painter,
    src: &Source<'_>,
    view: &View<'_>,
    p: f32,
    grow: bool,
) {
    if pt.group == Group::Line {
        let stroke = StrokeStyle {
            color: faded(pt.stroke.color, p),
            ..pt.stroke
        };
        emit_line(
            frame,
            &[],
            src,
            view.span,
            view.index,
            &pt.yt,
            stroke,
            1.0,
            view.x_of,
        );
        return;
    }
    let y_base = y_of_price(&pt.yt, pt.base);
    let width = if grow { p } else { 1.0 };
    for j in view.span.0..view.span.1 {
        let Some(n) = src.elem(j) else { continue };
        let from = if grow {
            collapsed(pt.group, n.v, pt.base)
        } else {
            n.v
        };
        let mut ys = [0.0f32; 4];
        for (k, y) in ys.iter_mut().enumerate() {
            let (a, b) = (y_of_price(&pt.yt, from[k]), y_of_price(&pt.yt, n.v[k]));
            *y = a + (b - a) * p;
        }
        pt.piece(
            frame,
            (view.x_of)(j as f64),
            (view.spacing as f32) * width,
            ys,
            y_base,
            (n.body, n.wick, n.border),
            1.0,
            p,
        );
    }
}

/// An old series following the camera, shrinking to its closes (candles,
/// narrowing too) or its base (bars) and fading.
fn draw_old_follow(
    frame: &mut Frame,
    os: &OldSeries,
    elems: &[OldElem],
    yt: &YTransform,
    view: &View<'_>,
    p: f64,
) {
    let pf = p as f32;
    let pt = Painter {
        group: os.group,
        kind: os.kind,
        base: if os.group == Group::Volume {
            0.0
        } else {
            os.base
        },
        yt: *yt,
        stroke: os.stroke,
        clip: (f32::NEG_INFINITY, f32::INFINITY),
    };
    if os.group == Group::Line {
        let stroke = StrokeStyle {
            color: faded(os.stroke.color, 1.0 - pf),
            ..os.stroke
        };
        polyline(
            frame,
            stroke,
            elems.iter().map(|o| {
                let x = index_of_time(view.index, o.t0)?;
                Some(PointPx {
                    x: (view.x_of)(x),
                    y: y_of_price(yt, o.v[3]),
                })
            }),
        );
        return;
    }
    let y_base = y_of_price(yt, pt.base);
    let narrow = if os.group == Group::Ohlc {
        1.0 - p
    } else {
        1.0
    };
    for o in elems {
        let (Some(l), Some(r)) = (
            index_of_time(view.index, o.c0),
            index_of_time(view.index, o.c1),
        ) else {
            continue;
        };
        let to = collapsed(os.group, o.v, os.base);
        let mut ys = [0.0f32; 4];
        for (k, y) in ys.iter_mut().enumerate() {
            let (a, b) = (y_of_price(yt, o.v[k]), y_of_price(yt, to[k]));
            *y = a + (b - a) * pf;
        }
        pt.piece(
            frame,
            (view.x_of)((l + r) * 0.5),
            ((r - l) * view.spacing * narrow) as f32,
            ys,
            y_base,
            (o.body, o.wick, o.border),
            1.0,
            o.alpha * (1.0 - pf),
        );
    }
}

/// An old series where it was drawn when the picture was kept, with alpha
/// `alpha` (a fade).
fn draw_old_fixed(frame: &mut Frame, os: &OldSeries, elems: &[OldElem], alpha: f32) {
    let pt = Painter {
        group: os.group,
        kind: os.kind,
        base: if os.group == Group::Volume {
            0.0
        } else {
            os.base
        },
        yt: os.yt,
        stroke: os.stroke,
        clip: (f32::NEG_INFINITY, f32::INFINITY),
    };
    if os.group == Group::Line {
        let stroke = StrokeStyle {
            color: faded(os.stroke.color, alpha),
            ..os.stroke
        };
        polyline(
            frame,
            stroke,
            elems.iter().map(|o| {
                Some(PointPx {
                    x: o.x,
                    y: y_of_price(&os.yt, o.v[3]),
                })
            }),
        );
        return;
    }
    let y_base = y_of_price(&os.yt, pt.base);
    for o in elems {
        let ys = o.v.map(|v| y_of_price(&os.yt, v));
        pt.piece(
            frame,
            o.x,
            o.w,
            ys,
            y_base,
            (o.body, o.wick, o.border),
            1.0,
            o.alpha * alpha,
        );
    }
}

/// Ends the polyline begun at `start` (if it has two points).
fn flush_polyline(frame: &mut Frame, start: &mut usize, stroke: StrokeStyle) {
    let len = frame.pools.points.len() - *start;
    if len >= 2 {
        frame.push_cmd(
            LayerId::Main,
            DrawCmd::Polyline {
                points: Span {
                    start: u32::try_from(*start).unwrap_or(u32::MAX),
                    len: u32::try_from(len).unwrap_or(0),
                },
                style: stroke,
            },
        );
    } else {
        frame.pools.points.truncate(*start);
    }
    *start = frame.pools.points.len();
}

/// Polylines through the points; `None` or a non-finite point breaks it.
fn polyline(frame: &mut Frame, stroke: StrokeStyle, pts: impl Iterator<Item = Option<PointPx>>) {
    if stroke.color.a == 0 {
        return;
    }
    let mut start = frame.pools.points.len();
    for pt in pts {
        match pt {
            Some(p) if p.x.is_finite() && p.y.is_finite() => frame.pools.points.push(p),
            _ => flush_polyline(frame, &mut start, stroke),
        }
    }
    flush_polyline(frame, &mut start, stroke);
}

/// A line morph: sampled at the denser of the old and the new points, so
/// both ends are exact (the points of the sparser series lie on its
/// segments); x follows the camera, y moves from the old value to the new.
#[allow(clippy::too_many_arguments)]
fn emit_line(
    frame: &mut Frame,
    old: &[OldElem],
    src: &Source<'_>,
    span: (i64, i64),
    index: &TimeIndex,
    yt: &YTransform,
    stroke: StrokeStyle,
    p: f32,
    x_of: impl Fn(f64) -> f32,
) {
    if stroke.color.a == 0 {
        return;
    }
    let (first, last) = match (old.first(), old.last()) {
        (Some(a), Some(b)) => (a.t0, b.t0),
        _ => (i64::MAX, i64::MIN),
    };
    let (lo, hi) = if old.is_empty() {
        (0.0, 0.0)
    } else {
        (
            index_of_time(index, first).unwrap_or(0.0),
            index_of_time(index, last).unwrap_or(0.0),
        )
    };
    let old_in_view = old.len() as f64 * ((span.1 - span.0) as f64 / (hi - lo).max(1.0)).min(1.0);
    let new_in_view = (span.1 - span.0) as f64;
    let mut start = frame.pools.points.len();
    let flush = |frame: &mut Frame, start: &mut usize| flush_polyline(frame, start, stroke);
    let point = |frame: &mut Frame, x: f64, a: Option<f64>, b: Option<f64>| {
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => (a, a),
            (None, Some(b)) => (b, b),
            (None, None) => return false,
        };
        let (ya, yb) = (y_of_price(yt, a), y_of_price(yt, b));
        let y = ya + (yb - ya) * p;
        let x = x_of(x);
        if !(x.is_finite() && y.is_finite()) {
            return false;
        }
        frame.pools.points.push(PointPx { x, y });
        true
    };
    if new_in_view >= old_in_view {
        for j in span.0..span.1 {
            let Some(t) = index.time_at(j) else { continue };
            let b = src.store.bar_at(j).map(|v| v[3]);
            if b.is_none() || !point(frame, j as f64, old_value_at(old, t), b) {
                flush(frame, &mut start);
            }
        }
    } else {
        // New points before and after the old ones are there from the
        // start (off the plot then), so the line never pops in.
        let new_point = |frame: &mut Frame, start: &mut usize, j: i64| {
            let b = src.store.bar_at(j).map(|v| v[3]);
            if b.is_none() || !point(frame, j as f64, None, b) {
                flush(frame, start);
            }
        };
        let mut j = span.0;
        while j < span.1 && index.time_at(j).is_some_and(|t| t < first) {
            new_point(frame, &mut start, j);
            j += 1;
        }
        for o in old {
            let Some(x) = index_of_time(index, o.t0) else {
                continue;
            };
            if x < span.0 as f64 - 1.0 || x > span.1 as f64 + 1.0 {
                continue;
            }
            if !point(frame, x, Some(o.v[3]), new_value_at(src.store, x)) {
                flush(frame, &mut start);
            }
        }
        let mut j = (hi.floor() as i64 + 1).max(span.0);
        while j < span.1 {
            new_point(frame, &mut start, j);
            j += 1;
        }
    }
    flush(frame, &mut start);
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn old(period: i64, n: i64) -> Vec<OldElem> {
        (0..n)
            .map(|k| OldElem {
                t0: k * period,
                t1: (k + 1) * period,
                ..OldElem::default()
            })
            .collect()
    }

    fn new(period: i64) -> impl Fn(i64) -> Option<NewElem> {
        move |j| {
            Some(NewElem {
                j,
                t0: j * period,
                t1: (j + 1) * period,
                v: [0.0; 4],
                body: Rgba::default(),
                wick: Rgba::default(),
                border: Rgba::default(),
            })
        }
    }

    /// (both, grow, fade) counts, and the new element of every `Both`.
    fn count(old: &[OldElem], period: i64, span: (i64, i64)) -> (usize, usize, usize, Vec<i64>) {
        let (mut b, mut g, mut f, mut js) = (0, 0, 0, Vec::new());
        pairs(old, new(period), span, |p| match p {
            Pair::Both { new: n, .. } => {
                b += 1;
                js.push(n.j);
            }
            Pair::Grow { .. } => g += 1,
            Pair::Fade(_) => f += 1,
        });
        (b, g, f, js)
    }

    proptest::proptest! {
        /// Any two periods and any offset between them: the pieces of every
        /// old element cover its time exactly once (overlaps add up to its
        /// length), and its piece count is the `n_old` each piece reports.
        #[test]
        fn pieces_cover_every_old_element(
            p_old in 1i64..240,
            p_new in 1i64..240,
            shift in 0i64..240,
            n in 1i64..60,
        ) {
            let (p_old, p_new, shift) = (p_old * MIN, p_new * MIN, shift * MIN);
            let o: Vec<OldElem> = old(p_old, n)
                .into_iter()
                .map(|e| OldElem { t0: e.t0 + shift, t1: e.t1 + shift, ..e })
                .collect();
            // New elements over everything the old ones cover.
            let span = (0, (shift + n * p_old) / p_new + 2);
            let mut covered = vec![0i64; o.len()];
            let mut pieces = vec![0u32; o.len()];
            let mut reported = vec![0u32; o.len()];
            let mut fades = 0;
            pairs(&o, new(p_new), span, |p| match p {
                Pair::Both { old: e, new: m, n_old, .. } => {
                    let k = ((e.t0 - shift) / p_old) as usize;
                    covered[k] += e.t1.min(m.t1) - e.t0.max(m.t0);
                    pieces[k] += 1;
                    reported[k] = n_old;
                }
                Pair::Fade(_) => fades += 1,
                Pair::Grow { .. } => {}
            });
            proptest::prop_assert_eq!(fades, 0);
            for k in 0..o.len() {
                proptest::prop_assert_eq!(covered[k], p_old, "old {} of {}", k, o.len());
                proptest::prop_assert_eq!(pieces[k], reported[k]);
            }
        }
    }

    #[test]
    fn five_minutes_merge_five_one_minute_bars() {
        let (b, g, f, js) = count(&old(MIN, 50), 5 * MIN, (0, 10));
        assert_eq!((b, g, f), (50, 0, 0));
        assert!(
            js.chunks(5)
                .enumerate()
                .all(|(k, c)| c.iter().all(|&j| j == k as i64))
        );
    }

    #[test]
    fn one_minute_bars_split_five_minute_ones() {
        let (b, g, f, js) = count(&old(5 * MIN, 10), MIN, (0, 50));
        assert_eq!((b, g, f), (50, 0, 0));
        assert_eq!(js, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn a_bar_across_a_boundary_flows_into_both_sides() {
        // 45m → 1h: 4 old bars cover 3 new ones; the 2nd and 3rd old bars
        // each straddle a boundary.
        let (b, g, f, js) = count(&old(45 * MIN, 4), 60 * MIN, (0, 3));
        assert_eq!((g, f), (0, 0));
        assert_eq!(b, 6);
        assert_eq!(js, [0, 0, 1, 1, 2, 2]);
    }

    #[test]
    fn unmatched_elements_grow_or_fade() {
        // Old covers 10..20 min, new covers 0..30 min in 5 min bars.
        let o: Vec<OldElem> = old(MIN, 20).into_iter().skip(10).collect();
        let (b, g, f, _) = count(&o, 5 * MIN, (0, 6));
        assert_eq!((b, g, f), (10, 4, 0));
        // New covers less than old: the rest fades.
        let (b, g, f, _) = count(&old(MIN, 20), 5 * MIN, (0, 2));
        assert_eq!((b, g, f), (10, 0, 10));
    }

    #[test]
    fn overlap_counts_on_both_sides() {
        let mut seen = Vec::new();
        pairs(&old(45 * MIN, 4), new(60 * MIN), (0, 3), |p| {
            if let Pair::Both { n_old, n_new, .. } = p {
                seen.push((n_old, n_new));
            }
        });
        // New bar 0 = old 0 + old 1 (which also feeds new 1), and so on.
        assert_eq!(seen, [(1, 2), (2, 2), (2, 2), (2, 2), (2, 2), (1, 2)]);
        let mut split = Vec::new();
        pairs(&old(5 * MIN, 2), new(MIN), (0, 10), |p| {
            if let Pair::Both { n_old, n_new, .. } = p {
                split.push((n_old, n_new));
            }
        });
        assert!(split.iter().all(|&c| c == (5, 1)));
    }

    #[test]
    fn shared_pieces_cover_like_one() {
        let c = Rgba {
            a: 128,
            ..Rgba::default()
        };
        let one = f64::from(shared(c, 4.0, 1.0).a) / 255.0;
        let together = 1.0 - (1.0 - one).powi(4);
        assert!((together - 128.0 / 255.0).abs() < 0.02);
        assert_eq!(shared(Rgba { a: 255, ..c }, 4.0, 1.0).a, 255);
    }

    #[test]
    fn easing_and_mixing() {
        assert_eq!(ease(0.0), 0.0);
        assert_eq!(ease(1.0), 1.0);
        assert!((ease(0.5) - 0.5).abs() < 1e-12);
        let (a, b) = (Rgba::hex(0x0000_0000), Rgba::hex(0x00ff_ffff));
        assert_eq!(mix(a, b, 0.5, 1.0).r, 128);
        assert_eq!(mix(a, a, 0.0, 0.5).a, 128);
        assert!((mix_price(1.0, 100.0, 0.5, true) - 10.0).abs() < 1e-9);
        assert_eq!(mix_price(1.0, 3.0, 0.5, false), 2.0);
    }
}
