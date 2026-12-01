//! Chart trading: price coordinates and draggable price lines
//! (r27).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use ferrochart_core::chart::{
    ChartEvent, ClickTarget, PriceLineDragPhase, PriceLineOptions, SeriesData, SeriesOptions,
};
use ferrochart_core::data::{PriceLineId, SeriesId};
use ferrochart_core::drawing::{Anchor, DrawingData};
use ferrochart_core::frame::SeriesKind;
use ferrochart_core::geom::{Css, PointCss, SizeCss};
use ferrochart_core::interaction::{
    Button, CursorIcon, InputEvent, InputResult, Key, Modifiers, PointerKind,
};
use ferrochart_core::price_scale::{PriceScaleMode, ScaleSide};
use ferrochart_core::testing::{MonoMeasurer, random_walk};
use ferrochart_core::{Chart, ChartOptions};

const START: i64 = 1_704_067_200_000;
const DPR: f32 = 2.0;

fn chart() -> (Chart, SeriesId) {
    let mut chart = Chart::new(ChartOptions::default());
    chart.resize(SizeCss { w: 800.0, h: 400.0 }, DPR);
    let id = chart
        .add_series(
            chart.main_pane(),
            SeriesKind::Candlestick,
            SeriesOptions::default(),
        )
        .unwrap();
    let data = random_walk(11, 300, START, 60_000).unwrap();
    chart.set_data(id, SeriesData::Ohlc(data)).unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.drain_events().for_each(drop);
    (chart, id)
}

#[test]
fn prices_and_coordinates_round_trip() {
    for mode in [
        PriceScaleMode::Normal,
        PriceScaleMode::Logarithmic,
        PriceScaleMode::Percentage,
    ] {
        for inverted in [false, true] {
            let (mut chart, id) = chart();
            let pane = chart.main_pane();
            let scale = chart.price_scale(pane, ScaleSide::Right).unwrap();
            scale.set_mode(mode).unwrap();
            scale.set_inverted(inverted);
            chart.build_frame(0.0, &MonoMeasurer);
            let plot = chart.layout().plot;
            let mut last = None;
            for f in [0.1, 0.4, 0.9] {
                let y = Css((plot.y + plot.h * f) / DPR);
                let p = chart.coordinate_to_price(id, y).unwrap();
                let back = chart.price_to_coordinate(id, p).unwrap();
                assert!((back.0 - y.0).abs() < 0.01, "{mode:?} {y:?} {back:?}");
                if let Some(l) = last {
                    assert_eq!(p > l, inverted, "{mode:?}");
                }
                last = Some(p);
            }
        }
    }
}

#[test]
fn coordinates_need_a_price_series_and_a_layout() {
    let (mut chart, id) = chart();
    let pane = chart.main_pane();
    let volume = chart
        .add_series(pane, SeriesKind::Volume, SeriesOptions::volume_of(id))
        .unwrap();
    assert_eq!(chart.price_to_coordinate(volume, 1.0), None);
    assert_eq!(chart.coordinate_to_price(volume, Css(10.0)), None);
    chart.remove_series(volume).unwrap();
    assert_eq!(chart.price_to_coordinate(volume, 1.0), None);
    assert_eq!(chart.price_to_coordinate(id, f64::NAN), None);

    let scale = chart.price_scale(pane, ScaleSide::Right).unwrap();
    scale.set_mode(PriceScaleMode::Logarithmic).unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    assert_eq!(chart.price_to_coordinate(id, 0.0), None);

    let mut empty = Chart::new(ChartOptions::default());
    let id = empty
        .add_series(
            empty.main_pane(),
            SeriesKind::Line,
            SeriesOptions::default(),
        )
        .unwrap();
    assert_eq!(empty.price_to_coordinate(id, 1.0), None);
    assert_eq!(empty.coordinate_to_price(id, Css(1.0)), None);
}

const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};

fn down_as(chart: &mut Chart, id: u64, kind: PointerKind, pos: PointCss) -> InputResult {
    chart.handle_input(InputEvent::PointerDown {
        id,
        kind,
        pos,
        button: Button::Left,
        mods: NONE,
        time_ms: 0.0,
    })
}

fn move_as(chart: &mut Chart, id: u64, kind: PointerKind, pos: PointCss) -> InputResult {
    chart.handle_input(InputEvent::PointerMove {
        id,
        kind,
        pos,
        mods: NONE,
        time_ms: 0.0,
    })
}

fn up_as(chart: &mut Chart, id: u64, kind: PointerKind, pos: PointCss) -> InputResult {
    chart.handle_input(InputEvent::PointerUp {
        id,
        kind,
        pos,
        button: Button::Left,
        mods: NONE,
        time_ms: 0.0,
    })
}

fn down(chart: &mut Chart, pos: PointCss) -> InputResult {
    down_as(chart, 0, PointerKind::Mouse, pos)
}

fn mv(chart: &mut Chart, pos: PointCss) -> InputResult {
    move_as(chart, 0, PointerKind::Mouse, pos)
}

fn up(chart: &mut Chart, pos: PointCss) -> InputResult {
    up_as(chart, 0, PointerKind::Mouse, pos)
}

fn escape(chart: &mut Chart) -> bool {
    chart
        .handle_input(InputEvent::Key {
            key: Key::Escape,
            pressed: true,
            mods: NONE,
        })
        .consumed
}

/// A point of the plot at fractions of its size.
fn at(chart: &Chart, fx: f32, fy: f32) -> PointCss {
    let p = chart.layout().plot;
    PointCss {
        x: (p.x + p.w * fx) / DPR,
        y: (p.y + p.h * fy) / DPR,
    }
}

fn below(p: PointCss, dy: f32) -> PointCss {
    PointCss {
        x: p.x,
        y: p.y + dy,
    }
}

/// A draggable line at the middle of the plot (empty space at its left end
/// may hold candles: lines come first), its price and where it is.
fn line(chart: &mut Chart, series: SeriesId, step: Option<f64>) -> (PriceLineId, f64, PointCss) {
    let pos = at(chart, 0.3, 0.5);
    let price = chart.coordinate_to_price(series, Css(pos.y)).unwrap();
    let id = chart
        .create_price_line(
            series,
            PriceLineOptions {
                price,
                draggable: true,
                price_step: step,
                ..Default::default()
            },
        )
        .unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.drain_events().for_each(drop);
    (id, price, pos)
}

fn drags(chart: &mut Chart) -> Vec<(PriceLineDragPhase, f64, f64)> {
    chart.build_frame(0.0, &MonoMeasurer);
    chart
        .drain_events()
        .filter_map(|e| match e {
            ChartEvent::PriceLineDrag {
                phase, from, price, ..
            } => Some((phase, from, price)),
            _ => None,
        })
        .collect()
}

fn price(chart: &Chart, id: PriceLineId) -> f64 {
    chart.price_line(id).unwrap().price
}

#[test]
fn dragging_a_line_reports_and_drops() {
    let (mut chart, s) = chart();
    let (id, from, pos) = line(&mut chart, s, None);
    let range = chart.time_scale().visible_range();
    assert_eq!(mv(&mut chart, pos).cursor, CursorIcon::NsResize);
    // Pressed 2 px off the line: it must not jump to the pointer.
    let press = below(pos, 2.0);
    assert!(down(&mut chart, press).consumed);
    mv(&mut chart, below(press, 10.0));
    mv(&mut chart, below(press, 30.0));
    let want = chart.coordinate_to_price(s, Css(pos.y + 30.0)).unwrap();
    let d = drags(&mut chart);
    assert_eq!(d.len(), 1, "moves are coalesced: {d:?}");
    assert_eq!(d[0].0, PriceLineDragPhase::Moving);
    assert_eq!(d[0].1, from);
    assert!((d[0].2 - want).abs() < 1e-3, "{} {want}", d[0].2);
    assert_eq!(price(&chart, id), from, "options change on release");
    mv(&mut chart, below(press, 40.0));
    up(&mut chart, below(press, 40.0));
    let d = drags(&mut chart);
    assert_eq!(d.len(), 1, "the pending move is dropped: {d:?}");
    assert_eq!(d[0].0, PriceLineDragPhase::Dropped);
    assert_eq!((d[0].1, d[0].2), (from, price(&chart, id)));
    assert!(price(&chart, id) < from);
    assert_eq!(chart.time_scale().visible_range(), range);
    // The host refuses.
    let back = PriceLineOptions {
        price: from,
        ..chart.price_line(id).unwrap().clone()
    };
    chart.update_price_line(id, back).unwrap();
    assert!(drags(&mut chart).is_empty());
}

#[test]
fn a_small_move_is_a_click() {
    let (mut chart, s) = chart();
    let (id, from, pos) = line(&mut chart, s, None);
    down(&mut chart, pos);
    mv(&mut chart, below(pos, 2.0));
    up(&mut chart, below(pos, 2.0));
    chart.build_frame(0.0, &MonoMeasurer);
    let events: Vec<_> = chart.drain_events().collect();
    assert!(events.iter().any(|e| matches!(e, ChartEvent::Click { target: Some(ClickTarget::PriceLine(l)), .. } if *l == id)));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, ChartEvent::PriceLineDrag { .. }))
    );
    assert_eq!(price(&chart, id), from);
}

#[test]
fn escape_and_cancel_go_back() {
    for by_key in [true, false] {
        let (mut chart, s) = chart();
        let (id, from, pos) = line(&mut chart, s, None);
        down(&mut chart, pos);
        mv(&mut chart, below(pos, 30.0));
        if by_key {
            assert!(escape(&mut chart));
        } else {
            chart.handle_input(InputEvent::PointerCancel { id: 0 });
        }
        assert_eq!(
            drags(&mut chart),
            [(PriceLineDragPhase::Cancelled, from, from)]
        );
        assert_eq!(price(&chart, id), from);
        up(&mut chart, below(pos, 30.0));
        assert!(drags(&mut chart).is_empty());
    }
}

#[test]
fn released_where_it_started_is_cancelled() {
    let (mut chart, s) = chart();
    let (id, from, pos) = line(&mut chart, s, Some(0.5));
    // On the step grid, so that the way back is exact.
    let from = (from * 2.0).round() / 2.0;
    let opts = PriceLineOptions {
        price: from,
        ..chart.price_line(id).unwrap().clone()
    };
    chart.update_price_line(id, opts).unwrap();
    let y = chart.price_to_coordinate(s, from).unwrap().0;
    let pos = PointCss { x: pos.x, y };
    drags(&mut chart);
    down(&mut chart, pos);
    mv(&mut chart, below(pos, 30.0));
    up(&mut chart, pos);
    assert_eq!(
        drags(&mut chart),
        [(PriceLineDragPhase::Cancelled, from, from)]
    );
}

#[test]
fn prices_snap_to_the_step() {
    let (mut chart, s) = chart();
    let (id, _, pos) = line(&mut chart, s, Some(0.1));
    down(&mut chart, pos);
    up(&mut chart, below(pos, 37.0));
    let p = price(&chart, id);
    assert_eq!(p, (p * 10.0).round() / 10.0);
    for step in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let opts = PriceLineOptions {
            price_step: Some(step),
            ..Default::default()
        };
        assert!(chart.create_price_line(s, opts.clone()).is_err());
        assert!(chart.update_price_line(id, opts).is_err());
    }
}

#[test]
fn the_line_stays_in_the_plot() {
    let (mut chart, s) = chart();
    let (id, _, pos) = line(&mut chart, s, None);
    down(&mut chart, pos);
    up(&mut chart, below(pos, 5000.0));
    let y = chart.price_to_coordinate(s, price(&chart, id)).unwrap();
    let plot = chart.layout().plot;
    assert!(y.0 * DPR <= plot.bottom() && y.0 * DPR > plot.bottom() - 2.0);
}

#[test]
fn removing_or_updating_during_a_drag() {
    let (mut chart, s) = chart();
    let (id, _, pos) = line(&mut chart, s, None);
    down(&mut chart, pos);
    mv(&mut chart, below(pos, 30.0));
    let opts = PriceLineOptions {
        title: "busy".into(),
        ..chart.price_line(id).unwrap().clone()
    };
    chart.update_price_line(id, opts).unwrap();
    up(&mut chart, below(pos, 30.0));
    assert_eq!(drags(&mut chart)[0].0, PriceLineDragPhase::Dropped);
    assert_eq!(chart.price_line(id).unwrap().title, "busy");

    let (mut chart, s) = self::chart();
    let (id, _, pos) = line(&mut chart, s, None);
    down(&mut chart, pos);
    mv(&mut chart, below(pos, 30.0));
    drags(&mut chart);
    chart.remove_price_line(id).unwrap();
    mv(&mut chart, below(pos, 40.0));
    up(&mut chart, below(pos, 40.0));
    assert!(drags(&mut chart).is_empty());

    let (mut chart, s) = self::chart();
    let (_, _, pos) = line(&mut chart, s, None);
    down(&mut chart, pos);
    mv(&mut chart, below(pos, 30.0));
    drags(&mut chart);
    chart.remove_series(s).unwrap();
    mv(&mut chart, below(pos, 40.0));
    up(&mut chart, below(pos, 40.0));
    assert!(drags(&mut chart).is_empty());
}

#[test]
fn priorities() {
    // A line that is not draggable lets the press pan.
    let (mut chart, s) = chart();
    let (id, _, pos) = line(&mut chart, s, None);
    let fixed = PriceLineOptions {
        draggable: false,
        ..chart.price_line(id).unwrap().clone()
    };
    chart.update_price_line(id, fixed).unwrap();
    let range = chart.time_scale().visible_range();
    down(&mut chart, pos);
    mv(
        &mut chart,
        PointCss {
            x: pos.x + 60.0,
            y: pos.y,
        },
    );
    up(
        &mut chart,
        PointCss {
            x: pos.x + 60.0,
            y: pos.y,
        },
    );
    assert_ne!(chart.time_scale().visible_range(), range);
    assert!(drags(&mut chart).is_empty());

    // The handle of the selected drawing comes before a line, its body after.
    let (mut chart, s) = self::chart();
    let (_, p, pos) = line(&mut chart, s, None);
    let pane = chart.main_pane();
    let range = chart.time_scale().visible_range();
    let t = chart
        .data_view()
        .time_index()
        .time_at(((range.0 + range.1) * 0.5) as i64);
    let time = t.unwrap();
    let h = chart
        .drawings()
        .add(
            pane,
            &DrawingData::new(
                "trend_line",
                vec![
                    Anchor { time, price: p },
                    Anchor {
                        time: time + 600_000,
                        price: p,
                    },
                ],
            ),
        )
        .unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    let index = chart.data_view().time_index().index_of(time).unwrap();
    let left = chart.layout().plot.x;
    let x = (left + chart.time_scale().index_to_x(index as f64).0) / DPR;
    let on_handle = PointCss { x, y: pos.y };
    down(&mut chart, on_handle);
    up(&mut chart, below(on_handle, 30.0));
    assert_eq!(drags(&mut chart).len(), 1, "not selected: the line moves");
    let (mut chart, s) = (chart, s);
    let l = chart
        .create_price_line(
            s,
            PriceLineOptions {
                price: p,
                draggable: true,
                ..Default::default()
            },
        )
        .unwrap();
    chart.drawings().select(Some(h)).unwrap();
    chart.build_frame(0.0, &MonoMeasurer);
    chart.drain_events().for_each(drop);
    down(&mut chart, on_handle);
    mv(&mut chart, below(on_handle, 30.0));
    up(&mut chart, below(on_handle, 30.0));
    assert!(drags(&mut chart).is_empty(), "selected: its handle moves");
    assert_eq!(price(&chart, l), p);
}

#[test]
fn a_second_finger_is_ignored_while_dragging_a_line() {
    let (mut chart, s) = chart();
    let (id, from, pos) = line(&mut chart, s, None);
    let touch = PointerKind::Touch;
    // 8 px off the line: within a finger's tolerance.
    let press = below(pos, 8.0);
    assert!(down_as(&mut chart, 1, touch, press).consumed);
    move_as(&mut chart, 1, touch, below(press, 6.0));
    assert!(drags(&mut chart).is_empty(), "8 px before a finger drags");
    move_as(&mut chart, 1, touch, below(press, 20.0));
    let range = chart.time_scale().visible_range();
    let second = at(&chart, 0.7, 0.2);
    down_as(&mut chart, 2, touch, second);
    move_as(&mut chart, 2, touch, below(second, 60.0));
    assert_eq!(chart.time_scale().visible_range(), range);
    up_as(&mut chart, 2, touch, second);
    up_as(&mut chart, 1, touch, below(press, 20.0));
    assert!(price(&chart, id) < from);
    assert_eq!(drags(&mut chart)[0].0, PriceLineDragPhase::Dropped);
}
