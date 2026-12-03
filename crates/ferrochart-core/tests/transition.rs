//! Transitions when the data is replaced (r30): the
//! camera starts at the old view and ends at the new one, the bars morph as
//! rectangles, the last frame is the frame without a transition, gestures
//! end it, a new transition starts from the picture of that moment, and the
//! price scale can be smoothed.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use ferrochart_core::chart::{SeriesData, SeriesOptions, Transition};
use ferrochart_core::data::{OhlcColumns, SeriesId};
use ferrochart_core::frame::{DrawCmd, Frame, Invalidation, LayerId, SeriesKind};
use ferrochart_core::geom::{PointCss, Px, SizeCss};
use ferrochart_core::interaction::{InputEvent, Modifiers};
use ferrochart_core::price_scale::ScaleSide;
use ferrochart_core::testing::{MonoMeasurer, random_walk};
use ferrochart_core::{Chart, ChartOptions};

const START: i64 = 1_704_067_200_000;
const MIN: i64 = 60_000;

/// One-minute bars aggregated into `period`.
fn aggregate(src: &OhlcColumns, period: i64) -> OhlcColumns {
    let mut out = OhlcColumns {
        time: Vec::new(),
        open: Vec::new(),
        high: Vec::new(),
        low: Vec::new(),
        close: Vec::new(),
        volume: Some(Vec::new()),
    };
    let vol = src.volume.as_ref();
    for k in 0..src.time.len() {
        let t = START + (src.time[k] - START).div_euclid(period) * period;
        let v = vol.map_or(0.0, |v| v[k]);
        if out.time.last() == Some(&t) {
            let n = out.time.len() - 1;
            out.high[n] = out.high[n].max(src.high[k]);
            out.low[n] = out.low[n].min(src.low[k]);
            out.close[n] = src.close[k];
            if let Some(ov) = out.volume.as_mut() {
                ov[n] += v;
            }
        } else {
            out.time.push(t);
            out.open.push(src.open[k]);
            out.high.push(src.high[k]);
            out.low.push(src.low[k]);
            out.close.push(src.close[k]);
            if let Some(ov) = out.volume.as_mut() {
                ov.push(v);
            }
        }
    }
    out
}

fn minutes(n: usize) -> OhlcColumns {
    random_walk(11, n, START, MIN).unwrap()
}

/// Candles with their volume, one-minute data, one frame built.
fn chart(n: usize) -> (Chart, SeriesId) {
    let mut chart = Chart::new(ChartOptions::default());
    chart.resize(SizeCss { w: 800.0, h: 450.0 }, 1.0);
    let pane = chart.main_pane();
    let id = chart
        .add_series(pane, SeriesKind::Candlestick, SeriesOptions::default())
        .unwrap();
    chart
        .add_series(pane, SeriesKind::Volume, SeriesOptions::volume_of(id))
        .unwrap();
    chart.set_data(id, SeriesData::Ohlc(minutes(n))).unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    (chart, id)
}

/// The drawing content of a frame (layer revisions differ between charts).
fn content(f: &Frame) -> String {
    format!(
        "{:?}{:?}{:?}{:?}",
        f.layers.iter().map(|l| &l.cmds).collect::<Vec<_>>(),
        f.pools,
        f.styles,
        f.size_px
    )
}

fn series_draws(f: &Frame) -> usize {
    f.layers[LayerId::Main as usize]
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Series(_)))
        .count()
}

fn rect_count(f: &Frame) -> usize {
    f.layers[LayerId::Main as usize]
        .cmds
        .iter()
        .map(|c| match c {
            DrawCmd::Rects(s) => s.len as usize,
            _ => 0,
        })
        .sum()
}

/// Mean x center of the main layer's rectangles on the plot.
fn mean_x(chart: &Chart) -> f32 {
    let (f, plot) = (chart.frame(), chart.layout().plot);
    let mut sum = 0.0;
    let mut n = 0.0;
    for c in &f.layers[LayerId::Main as usize].cmds {
        if let DrawCmd::Rects(s) = c {
            for r in &f.pools.rects[s.start as usize..(s.start + s.len) as usize] {
                let x = r.rect.x + r.rect.w * 0.5;
                if x >= plot.x && x <= plot.x + plot.w && r.rect.y < plot.y + plot.h {
                    sum += x;
                    n += 1.0;
                }
            }
        }
    }
    sum / n
}

fn price_range(chart: &mut Chart) -> (f64, f64) {
    let pane = chart.main_pane();
    chart.price_scale(pane, ScaleSide::Right).unwrap().range()
}

/// Time at the left and right plot edges.
fn edge_times(chart: &mut Chart) -> (f64, f64) {
    let (from, to) = chart.time_scale().visible_range();
    let index = chart.data_view().time_index();
    let (first, last) = (index.first_index(), index.end_index() - 1);
    let at = |x: f64| {
        let j = (x.floor() as i64).clamp(first, last - 1);
        let (a, b) = (index.time_at(j).unwrap(), index.time_at(j + 1).unwrap());
        a as f64 + (x - j as f64) * (b - a) as f64
    };
    (at(from), at(to))
}

#[test]
fn a_live_switch_ends_on_the_frame_without_a_transition() {
    let (mut a, id_a) = chart(3000);
    let (mut b, id_b) = chart(3000);
    let five = aggregate(&minutes(3000), 5 * MIN);

    a.begin_transition(Transition::default());
    a.set_data(id_a, SeriesData::Ohlc(five.clone())).unwrap();
    for t in [16.0, 100.0, 200.0, 300.0] {
        a.build_frame(t, &MonoMeasurer);
        assert!(a.is_animating());
    }
    a.build_frame(400.0, &MonoMeasurer);
    assert!(!a.is_animating());
    assert_eq!(a.transition_progress(), None);

    b.set_data(id_b, SeriesData::Ohlc(five)).unwrap();
    b.build_frame(400.0, &MonoMeasurer);
    assert_eq!(content(a.frame()), content(b.frame()));
}

#[test]
fn the_first_frame_shows_the_old_view_and_the_bars_as_pieces() {
    let (mut chart, id) = chart(3000);
    let old_range = price_range(&mut chart);
    let old_edges = edge_times(&mut chart);
    chart.begin_transition(Transition::default());
    assert_eq!(chart.transition_progress(), Some(0.0));
    assert!(chart.needs_redraw() >= Invalidation::Light);
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&minutes(3000), 5 * MIN)))
        .unwrap();
    chart.build_frame(16.0, &MonoMeasurer);
    let f = chart.frame();
    assert_eq!(series_draws(f), 0, "candles and volume are drawn as pieces");
    assert!(rect_count(f) > 100);
    assert_eq!(price_range(&mut chart), old_range);
    let edges = edge_times(&mut chart);
    assert!((edges.0 - old_edges.0).abs() < 1.0 && (edges.1 - old_edges.1).abs() < 1.0);

    // Halfway, the view is between the old and the new.
    chart.build_frame(16.0 + 175.0, &MonoMeasurer);
    let p = chart.transition_progress().unwrap();
    assert!((p - 0.5).abs() < 1e-6);
    let mid = edge_times(&mut chart);
    assert!(
        mid.0 < old_edges.0,
        "the camera zooms out: more time is visible"
    );
}

#[test]
fn splitting_and_uneven_periods_morph_too() {
    for (from, to) in [(5, 1), (45, 60), (60, 45)] {
        let base = minutes(6000);
        let (mut chart, id) = chart(10);
        chart
            .set_data(id, SeriesData::Ohlc(aggregate(&base, from * MIN)))
            .unwrap();
        chart.build_frame(0.0, &MonoMeasurer);
        chart.begin_transition(Transition::default());
        chart
            .set_data(id, SeriesData::Ohlc(aggregate(&base, to * MIN)))
            .unwrap();
        chart.build_frame(16.0, &MonoMeasurer);
        assert_eq!(series_draws(chart.frame()), 0, "{from}m → {to}m");
        assert!(rect_count(chart.frame()) > 0, "{from}m → {to}m");
        chart.build_frame(1000.0, &MonoMeasurer);
        assert!(
            series_draws(chart.frame()) > 0,
            "{from}m → {to}m ends as usual"
        );
    }
}

#[test]
fn a_new_transition_starts_from_the_picture_of_that_moment() {
    let base = minutes(3000);
    let (mut chart, id) = chart(3000);
    chart.begin_transition(Transition::default());
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&base, 5 * MIN)))
        .unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.build_frame(150.0, &MonoMeasurer);
    let (before_x, before_range) = (mean_x(&chart), price_range(&mut chart));
    let before_edges = edge_times(&mut chart);

    chart.begin_transition(Transition::default());
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&base, 15 * MIN)))
        .unwrap();
    chart.build_frame(150.0, &MonoMeasurer);
    assert_eq!(chart.transition_progress(), Some(0.0));
    assert_eq!(price_range(&mut chart), before_range);
    let edges = edge_times(&mut chart);
    let span = before_edges.1 - before_edges.0;
    assert!((edges.0 - before_edges.0).abs() < span * 0.01);
    assert!((edges.1 - before_edges.1).abs() < span * 0.01);
    let x = mean_x(&chart);
    assert!((x - before_x).abs() < 8.0, "{x} vs {before_x}");
    chart.build_frame(1000.0, &MonoMeasurer);
    assert!(!chart.is_animating());
}

#[test]
fn gestures_end_the_transition() {
    let (mut chart, id) = chart(3000);
    chart.begin_transition(Transition::default());
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&minutes(3000), 5 * MIN)))
        .unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.handle_input(InputEvent::PointerMove {
        id: 0,
        kind: ferrochart_core::interaction::PointerKind::Mouse,
        pos: PointCss { x: 300.0, y: 200.0 },
        mods: Modifiers::default(),
        time_ms: 10.0,
    });
    assert!(
        chart.transition_progress().is_some(),
        "moving does not end it"
    );
    chart.handle_input(InputEvent::Wheel {
        pos: PointCss { x: 300.0, y: 200.0 },
        delta: ferrochart_core::interaction::WheelDelta::Lines { x: 0.0, y: 1.0 },
        mods: Modifiers::default(),
    });
    assert_eq!(chart.transition_progress(), None);
    chart.build_frame(30.0, &MonoMeasurer);
    assert!(series_draws(chart.frame()) > 0);
}

#[test]
fn no_duration_means_no_transition() {
    for d in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let (mut chart, _) = chart(500);
        chart.begin_transition(Transition {
            duration_ms: d,
            ..Transition::default()
        });
        assert_eq!(chart.transition_progress(), None, "{d}");
    }
    // Before the first frame there is no picture to keep.
    let mut fresh = Chart::new(ChartOptions::default());
    fresh.begin_transition(Transition::default());
    assert_eq!(fresh.transition_progress(), None);
}

#[test]
fn a_scrolled_back_view_keeps_the_time_at_the_right_edge() {
    let (mut chart, id) = chart(3000);
    chart.time_scale().scroll_by(Px(2000.0));
    chart.build_frame(0.0, &MonoMeasurer);
    let right = edge_times(&mut chart).1;
    chart.begin_transition(Transition::default());
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&minutes(3000), 5 * MIN)))
        .unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.build_frame(1000.0, &MonoMeasurer);
    let after = edge_times(&mut chart).1;
    assert!(
        (after - right).abs() < (5 * MIN) as f64,
        "{after} vs {right}"
    );
}

#[test]
fn too_many_pieces_move_only_the_view() {
    let (mut chart, id) = chart(200_000);
    chart.time_scale().fit_content();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.begin_transition(Transition::default());
    chart
        .set_data(id, SeriesData::Ohlc(aggregate(&minutes(200_000), 5 * MIN)))
        .unwrap();
    chart.build_frame(16.0, &MonoMeasurer);
    assert!(chart.is_animating());
    assert!(series_draws(chart.frame()) > 0, "drawn from the new data");
}

#[test]
fn price_smoothing_moves_toward_the_new_range() {
    let (mut chart, id) = chart(300);
    let pane = chart.main_pane();
    let last = minutes(300);
    let n = last.time.len() - 1;
    let spike = |chart: &mut Chart, high: f64| {
        chart
            .update_last(
                id,
                ferrochart_core::data::BarUpdate {
                    time: last.time[n],
                    open: last.open[n],
                    high,
                    low: last.low[n],
                    close: last.close[n],
                    volume: last.volume.as_ref().map(|v| v[n]),
                },
            )
            .unwrap();
    };
    // Off: the range jumps at once.
    let before = price_range(&mut chart).1;
    spike(&mut chart, before * 1.5);
    chart.build_frame(16.0, &MonoMeasurer);
    let jumped = price_range(&mut chart).1;
    assert!(jumped >= before * 1.5 - 1e-9);
    spike(&mut chart, last.high[n]);
    chart.build_frame(32.0, &MonoMeasurer);

    // On: it moves part of the way per frame and settles.
    chart
        .price_scale(pane, ScaleSide::Right)
        .unwrap()
        .set_smoothing_ms(100.0)
        .unwrap();
    chart.build_frame(48.0, &MonoMeasurer);
    let start = price_range(&mut chart).1;
    spike(&mut chart, start * 1.5);
    chart.build_frame(64.0, &MonoMeasurer);
    let first = price_range(&mut chart).1;
    assert!(first > start && first < start * 1.5, "{start} {first}");
    assert!(chart.needs_redraw() >= Invalidation::Light);
    assert!(chart.is_animating());
    let mut t = 64.0;
    while chart.needs_redraw() >= Invalidation::Light && t < 5000.0 {
        t += 16.0;
        chart.build_frame(t, &MonoMeasurer);
    }
    assert!(t < 2000.0, "settles");
    assert!(!chart.is_animating());
    assert!(price_range(&mut chart).1 >= start * 1.5 - 1e-6);
}

fn closes(src: &OhlcColumns) -> ferrochart_core::data::ValueColumns {
    ferrochart_core::data::ValueColumns {
        time: src.time.clone(),
        value: src.close.clone(),
        color: None,
    }
}

fn polylines(f: &Frame) -> usize {
    f.layers[LayerId::Main as usize]
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Polyline { .. }))
        .count()
}

/// Candles (with volume) replaced by a line of their closes, then the line
/// replaced by candles again; with or without transitions.
fn switch_types(transition: bool) -> (Chart, Vec<(usize, usize, usize)>) {
    let data = minutes(3000);
    let (mut c, id) = chart(3000);
    let mut seen = Vec::new();
    let mut look = |c: &Chart| {
        let f = c.frame();
        seen.push((series_draws(f), rect_count(f), polylines(f)));
    };
    if transition {
        c.begin_transition(Transition::default());
    }
    c.remove_series(id).unwrap();
    let pane = c.main_pane();
    let line = c
        .add_series(pane, SeriesKind::Line, SeriesOptions::default())
        .unwrap();
    c.set_data(line, SeriesData::Value(closes(&data))).unwrap();
    c.build_frame(16.0, &MonoMeasurer);
    c.build_frame(180.0, &MonoMeasurer);
    look(&c);
    c.build_frame(1000.0, &MonoMeasurer);
    if transition {
        c.begin_transition(Transition::default());
    }
    c.remove_series(line).unwrap();
    let candles = c
        .add_series(pane, SeriesKind::Candlestick, SeriesOptions::default())
        .unwrap();
    c.add_series(pane, SeriesKind::Volume, SeriesOptions::volume_of(candles))
        .unwrap();
    c.set_data(candles, SeriesData::Ohlc(data)).unwrap();
    c.build_frame(1016.0, &MonoMeasurer);
    c.build_frame(1180.0, &MonoMeasurer);
    look(&c);
    c.build_frame(2000.0, &MonoMeasurer);
    (c, seen)
}

#[test]
fn candles_turn_into_a_line_and_back() {
    let (a, seen) = switch_types(true);
    let (b, _) = switch_types(false);
    // Candles → line: the candles shrink (rectangles), the line fades in.
    let (draws, rects, lines) = seen[0];
    assert_eq!(draws, 0);
    assert!(rects > 100 && lines >= 1, "{seen:?}");
    // Line → candles: the line fades out, candles and volume grow.
    let (draws, rects, lines) = seen[1];
    assert_eq!(draws, 0);
    assert!(rects > 100 && lines >= 1, "{seen:?}");
    assert!(!a.is_animating());
    assert_eq!(content(a.frame()), content(b.frame()));
}

#[test]
fn candles_and_heikin_ashi_morph_into_each_other() {
    let run = |transition: bool| {
        let (mut c, id) = chart(3000);
        if transition {
            c.begin_transition(Transition::default());
        }
        c.remove_series(id).unwrap();
        let pane = c.main_pane();
        let ha = c
            .add_series(pane, SeriesKind::HeikinAshi, SeriesOptions::default())
            .unwrap();
        c.set_data(ha, SeriesData::Ohlc(minutes(3000))).unwrap();
        c.build_frame(16.0, &MonoMeasurer);
        c.build_frame(180.0, &MonoMeasurer);
        let mid = (series_draws(c.frame()), rect_count(c.frame()));
        c.build_frame(1000.0, &MonoMeasurer);
        (c, mid)
    };
    let (a, (draws, rects)) = run(true);
    assert_eq!(draws, 0);
    assert!(rects > 100);
    let (b, _) = run(false);
    assert_eq!(content(a.frame()), content(b.frame()));
}

#[test]
fn a_symbol_switch_fades_with_the_new_view_at_once() {
    let mut other = random_walk(99, 3000, START, MIN).unwrap();
    for v in [
        &mut other.open,
        &mut other.high,
        &mut other.low,
        &mut other.close,
    ] {
        for x in v.iter_mut() {
            *x *= 10.0;
        }
    }
    let fade = Transition {
        kind: ferrochart_core::chart::TransitionKind::Fade,
        ..Transition::default()
    };
    let (mut a, id_a) = chart(3000);
    let (mut b, id_b) = chart(3000);
    let old_range = price_range(&mut a);
    a.begin_transition(fade);
    a.set_data(id_a, SeriesData::Ohlc(other.clone())).unwrap();
    b.set_data(id_b, SeriesData::Ohlc(other)).unwrap();
    a.build_frame(16.0, &MonoMeasurer);
    b.build_frame(16.0, &MonoMeasurer);
    let new_range = price_range(&mut b);
    assert_ne!(old_range, new_range);
    assert_eq!(
        price_range(&mut a),
        new_range,
        "the price scale is new at once"
    );
    assert_eq!(series_draws(a.frame()), 0);
    assert!(rect_count(a.frame()) > 100);
    a.build_frame(190.0, &MonoMeasurer);
    assert!(a.is_animating());
    a.build_frame(1000.0, &MonoMeasurer);
    b.build_frame(1000.0, &MonoMeasurer);
    assert!(!a.is_animating());
    assert_eq!(content(a.frame()), content(b.frame()));
}

#[test]
fn interrupting_a_type_switch_starts_from_its_end() {
    let data = minutes(3000);
    let (mut c, id) = chart(3000);
    c.begin_transition(Transition::default());
    c.remove_series(id).unwrap();
    let pane = c.main_pane();
    let line = c
        .add_series(pane, SeriesKind::Line, SeriesOptions::default())
        .unwrap();
    c.set_data(line, SeriesData::Value(closes(&data))).unwrap();
    c.build_frame(0.0, &MonoMeasurer);
    c.build_frame(100.0, &MonoMeasurer);
    c.begin_transition(Transition::default());
    c.set_data(line, SeriesData::Value(closes(&aggregate(&data, 5 * MIN))))
        .unwrap();
    c.build_frame(100.0, &MonoMeasurer);
    assert_eq!(c.transition_progress(), Some(0.0));
    assert!(polylines(c.frame()) >= 1);
    c.build_frame(1000.0, &MonoMeasurer);
    assert!(!c.is_animating());
}

#[test]
fn volume_new_to_the_pane_starts_at_its_own_height() {
    let data = minutes(3000);
    let mut c = Chart::new(ChartOptions::default());
    c.resize(SizeCss { w: 800.0, h: 450.0 }, 1.0);
    let pane = c.main_pane();
    let line = c
        .add_series(pane, SeriesKind::Line, SeriesOptions::default())
        .unwrap();
    c.set_data(line, SeriesData::Value(closes(&data))).unwrap();
    c.build_frame(0.0, &MonoMeasurer);
    c.begin_transition(Transition::default());
    c.remove_series(line).unwrap();
    let candles = c
        .add_series(pane, SeriesKind::Candlestick, SeriesOptions::default())
        .unwrap();
    c.add_series(pane, SeriesKind::Volume, SeriesOptions::volume_of(candles))
        .unwrap();
    c.set_data(candles, SeriesData::Ohlc(data)).unwrap();
    c.build_frame(16.0, &MonoMeasurer);
    let (f, plot) = (c.frame(), c.layout().plot);
    let tallest = f.layers[LayerId::Main as usize]
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::Rects(s) => Some(&f.pools.rects[s.start as usize..(s.start + s.len) as usize]),
            _ => None,
        })
        .flatten()
        .map(|r| r.rect.h)
        .fold(0.0f32, f32::max);
    assert!(
        tallest > 0.0 && tallest < plot.h * 0.5,
        "{tallest} of {}",
        plot.h
    );
}

/// Tallest rectangle of the main layer.
fn tallest_rect(f: &Frame) -> f32 {
    f.layers[LayerId::Main as usize]
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::Rects(s) => Some(&f.pools.rects[s.start as usize..(s.start + s.len) as usize]),
            _ => None,
        })
        .flatten()
        .map(|r| r.rect.h)
        .fold(0.0f32, f32::max)
}

#[test]
fn volume_keeps_its_height_while_bars_split() {
    let base = minutes(6000);
    let (mut c, id) = chart(10);
    c.set_data(id, SeriesData::Ohlc(aggregate(&base, 5 * MIN)))
        .unwrap();
    c.time_scale().set_bar_spacing(10.0);
    c.build_frame(0.0, &MonoMeasurer);
    let before = tallest_rect(c.frame());
    c.begin_transition(Transition::default());
    c.set_data(id, SeriesData::Ohlc(base)).unwrap();
    c.build_frame(1000.0, &MonoMeasurer);
    c.build_frame(1000.0 + 0.25 * 350.0, &MonoMeasurer);
    let plot = c.layout().plot;
    let during = tallest_rect(c.frame());
    assert!(
        during < plot.h * 0.5,
        "{during} of {} (before: {before})",
        plot.h
    );
}

/// Candles with volume on `data` of `seed`, scrolled back by `back` px, one
/// frame built.
fn chart_of(data: OhlcColumns, back: f32) -> (Chart, SeriesId) {
    let mut chart = Chart::new(ChartOptions::default());
    chart.resize(SizeCss { w: 800.0, h: 450.0 }, 1.0);
    let pane = chart.main_pane();
    let id = chart
        .add_series(pane, SeriesKind::Candlestick, SeriesOptions::default())
        .unwrap();
    chart
        .add_series(pane, SeriesKind::Volume, SeriesOptions::volume_of(id))
        .unwrap();
    chart.set_data(id, SeriesData::Ohlc(data)).unwrap();
    chart.time_scale().scroll_by(Px(back));
    chart.build_frame(0.0, &MonoMeasurer);
    (chart, id)
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]

    /// Any two periods, either kind, any scroll position: the frame after
    /// the transition is the frame without one.
    #[test]
    fn the_end_of_any_transition_is_the_plain_switch(
        seed in 0u64..1000,
        from in 1i64..120,
        to in 1i64..120,
        fade in proptest::bool::ANY,
        back in 0.0f32..3000.0,
    ) {
        let base = random_walk(seed, 4000, START, MIN).unwrap();
        let (old, new) = (aggregate(&base, from * MIN), aggregate(&base, to * MIN));
        let (mut a, id_a) = chart_of(old.clone(), back);
        let (mut b, id_b) = chart_of(old, back);
        let kind = if fade {
            ferrochart_core::chart::TransitionKind::Fade
        } else {
            ferrochart_core::chart::TransitionKind::Morph
        };
        a.begin_transition(Transition { kind, ..Transition::default() });
        a.set_data(id_a, SeriesData::Ohlc(new.clone())).unwrap();
        a.build_frame(16.0, &MonoMeasurer);
        a.build_frame(200.0, &MonoMeasurer);
        a.build_frame(400.0, &MonoMeasurer);
        proptest::prop_assert!(!a.is_animating());
        // The plain switch, with the view the transition ends on (a morph
        // keeps the spacing and the right-edge time).
        b.set_data(id_b, SeriesData::Ohlc(new)).unwrap();
        let (spacing, offset) = (a.time_scale().bar_spacing(), a.time_scale().right_offset());
        b.time_scale().set_bar_spacing(spacing);
        b.time_scale().set_right_offset(offset);
        b.build_frame(400.0, &MonoMeasurer);
        proptest::prop_assert_eq!(content(a.frame()), content(b.frame()));
    }
}

#[test]
fn three_quick_switches_stay_continuous() {
    let base = minutes(6000);
    let (mut c, id) = chart(10);
    c.set_data(id, SeriesData::Ohlc(base.clone())).unwrap();
    c.build_frame(0.0, &MonoMeasurer);
    let mut t = 0.0;
    for period in [5, 15, 60] {
        t += 120.0;
        c.build_frame(t, &MonoMeasurer);
        let (x, range, edges) = (mean_x(&c), price_range(&mut c), edge_times(&mut c));
        c.begin_transition(Transition::default());
        c.set_data(id, SeriesData::Ohlc(aggregate(&base, period * MIN)))
            .unwrap();
        c.build_frame(t, &MonoMeasurer);
        assert_eq!(c.transition_progress(), Some(0.0), "{period}m");
        assert_eq!(price_range(&mut c), range, "{period}m");
        let now = edge_times(&mut c);
        let span = edges.1 - edges.0;
        assert!((now.0 - edges.0).abs() < span * 0.01, "{period}m");
        assert!((now.1 - edges.1).abs() < span * 0.01, "{period}m");
        // From rest the candles were drawn as a series, not as pieces:
        // the pieces are compared once a transition is interrupted.
        if period != 5 {
            assert!(
                (mean_x(&c) - x).abs() < 8.0,
                "{period}m: {} vs {x}",
                mean_x(&c)
            );
        }
    }
    c.build_frame(t + 1000.0, &MonoMeasurer);
    assert!(!c.is_animating());
}

#[test]
fn live_updates_during_a_transition_change_only_its_end() {
    let base = minutes(3000);
    let five = aggregate(&base, 5 * MIN);
    let n = five.time.len() - 1;
    let tick = |close: f64| ferrochart_core::data::BarUpdate {
        time: five.time[n],
        open: five.open[n],
        high: five.high[n].max(close),
        low: five.low[n].min(close),
        close,
        volume: five.volume.as_ref().map(|v| v[n] + 1.0),
    };
    let next = |k: i64| OhlcColumns {
        time: vec![five.time[n] + k * 5 * MIN],
        open: vec![five.close[n]],
        high: vec![five.close[n] * 1.01],
        low: vec![five.close[n] * 0.99],
        close: vec![five.close[n] * 1.005],
        volume: Some(vec![10.0]),
    };
    let run = |transition: bool| {
        let (mut c, id) = chart(3000);
        if transition {
            c.begin_transition(Transition::default());
        }
        c.set_data(id, SeriesData::Ohlc(five.clone())).unwrap();
        c.build_frame(16.0, &MonoMeasurer);
        c.update_last(id, tick(five.close[n] * 1.02)).unwrap();
        c.build_frame(100.0, &MonoMeasurer);
        assert_eq!(c.is_animating(), transition);
        c.append(id, SeriesData::Ohlc(next(1))).unwrap();
        c.build_frame(200.0, &MonoMeasurer);
        assert_eq!(c.is_animating(), transition);
        c.build_frame(1000.0, &MonoMeasurer);
        c
    };
    let (a, b) = (run(true), run(false));
    assert!(!a.is_animating());
    assert_eq!(content(a.frame()), content(b.frame()));
}
