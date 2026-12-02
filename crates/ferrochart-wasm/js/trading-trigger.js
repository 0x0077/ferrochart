// Line triggers for @ferrochart/core: an order or an alert fires when the
// price reaches or crosses a drawn line.
//
//   import { createLineTrigger } from '@ferrochart/core/trading-trigger';
//   const t = createLineTrigger(chart, id, { mode: 'crossUp', onTrigger: (e) => { ... } });
//   t.update(bar.time, price);
//
// The trigger only reports that the line was hit. Sending an order or a
// notification is the page's own.

/** Spacing (ms) assumed beyond the data when it has a single bar (as the core). */
const DEFAULT_STEP_MS = 60_000;

const KINDS = ['trend_line', 'ray', 'extended_line', 'horizontal_line', 'horizontal_ray'];
const MODES = ['touch', 'crossUp', 'crossDown', 'close'];

const ms = (t) => (t instanceof Date ? t.getTime() : typeof t === 'bigint' ? Number(t) : t);

/** Logical index of `time` by the core's rules: exact on bars, interpolated
 * between them, extrapolated beyond the data with the spacing of the two
 * bars at that end; `null` without data. */
export function logicalIndexOf(chart, time) {
  const t = ms(time);
  if (!Number.isFinite(t)) return null;
  const exact = chart.indexOfTime(t);
  if (exact !== null) return exact;
  const r = chart.dataRange();
  if (!r) return null;
  const at = (i) => chart.timeAtIndex(i);
  const [t0, t1] = [at(r.from), at(r.to)];
  const step = (a, b) => (a !== null && b !== null && b > a ? b - a : DEFAULT_STEP_MS);
  if (t > t1) return r.to + (t - t1) / step(at(r.to - 1), t1);
  if (t < t0) return r.from - (t0 - t) / step(t0, at(r.from + 1));
  // The first bar after `time`: times[lo - 1] < t < times[lo].
  let lo = r.from + 1;
  let hi = r.to;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (at(mid) < t) lo = mid + 1;
    else hi = mid;
  }
  const [a, b] = [at(lo - 1), at(lo)];
  return lo - 1 + (t - a) / (b - a);
}

/** Fires `onTrigger` when the price reaches or crosses a line drawing. */
export function createLineTrigger(chart, drawing, options) {
  const { mode = 'touch', once = true, onTrigger } = options ?? {};
  const d = chart.drawings;
  const data = d.get(drawing);
  if (!data) throw new TypeError(`no drawing ${drawing}`);
  if (!KINDS.includes(data.kind)) throw new TypeError(`'${data.kind}' drawings cannot trigger`);
  if (!MODES.includes(mode)) throw new TypeError("'mode' must be 'touch', 'crossUp', 'crossDown' or 'close'");
  if (typeof onTrigger !== 'function') throw new TypeError("'onTrigger' must be a function");
  let active = true;
  let destroyed = false;
  /** Side of the price against the line at the last update: -1, 0, 1 or null (no base). */
  let side = null;

  function lineAt(time) {
    if (!active) return null;
    const g = d.get(drawing);
    // Removed (the event comes later for a removal from code): for good, even if undone.
    if (!g) {
      active = false;
      return null;
    }
    const i = logicalIndexOf(chart, time);
    if (i === null) return null;
    const [a, b] = g.anchors;
    if (g.kind === 'horizontal_line') return a.price;
    const ia = logicalIndexOf(chart, a.time);
    if (ia === null) return null;
    if (g.kind === 'horizontal_ray') return i >= ia ? a.price : null;
    const ib = logicalIndexOf(chart, b.time);
    if (ib === null || ib === ia) return null;
    const u = (i - ia) / (ib - ia);
    // trend_line: between the anchors; ray: from the first through the second.
    if (g.kind === 'trend_line' ? u < 0 || u > 1 : g.kind === 'ray' ? u < 0 : false) return null;
    const pane = d.paneOf(drawing);
    if (chart.priceScale(pane).mode === 'logarithmic') {
      if (!(a.price > 0 && b.price > 0)) return null;
      return Math.exp(Math.log(a.price) + u * (Math.log(b.price) - Math.log(a.price)));
    }
    return a.price + u * (b.price - a.price);
  }

  function hit(prev, now) {
    if (prev === null) return false;
    if (mode === 'crossUp') return prev < 0 && now >= 0;
    if (mode === 'crossDown') return prev > 0 && now <= 0;
    if (mode === 'close') return prev * now < 0;
    return prev !== 0 && (now === 0 || prev * now < 0);
  }

  // A moved line takes a new base, so dragging it over the price does not fire.
  const onModified = ({ id }) => { if (id === drawing) side = null; };
  const onRemoved = ({ id }) => { if (id === drawing) active = false; };
  chart.on('drawingModified', onModified);
  chart.on('drawingRemoved', onRemoved);

  return {
    get active() {
      if (active && !d.get(drawing)) active = false;
      return active;
    },
    lineAt,
    update(time, price, closed = false) {
      if (!active || typeof price !== 'number' || !Number.isFinite(price)) return false;
      if (mode === 'close' && !closed) return false;
      const line = lineAt(time);
      if (line === null) {
        side = null;
        return false;
      }
      const now = Math.sign(price - line);
      const fired = hit(side, now);
      // A close on the line keeps the side it came from.
      if (!(mode === 'close' && now === 0 && side !== null)) side = now;
      if (!fired) return false;
      if (once) active = false;
      onTrigger({ drawing, mode, time: ms(time), price, line });
      return true;
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      active = false;
      chart.off('drawingModified', onModified);
      chart.off('drawingRemoved', onRemoved);
    },
  };
}
