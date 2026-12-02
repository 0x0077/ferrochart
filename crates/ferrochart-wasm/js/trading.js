// Chart trading tools for @ferrochart/core: size a position by risk, place it
// from the chart, drag order lines, ladder orders, trail stops, estimate
// liquidation and mark fills.
//
//   import { createTradeTicket, createTradingLines } from '@ferrochart/core/trading';
//   const ticket = createTradeTicket(chart, series, { canvas, risk: 100, onPlaceOrder: async (intent) => { ... } });
//   chart.drawings.startTool('long_position');
//
// The tools only report what the user wants (intents). They make no network
// requests and keep no credentials or accounts: sending orders, signing and
// risk checks are the page's own.

/** Removes floating-point noise such as 0.30000000000000004. */
const clean = (v) => Number(v.toPrecision(12));

const positive = (v) => typeof v === 'number' && Number.isFinite(v) && v > 0;

/** Units to trade so that going from `entry` to `stop` loses `risk`, rounded
 * down to a multiple of `step`; 0 when there is none. */
export function riskQuantity({ entry, stop, risk, step }) {
  const distance = Math.abs(entry - stop);
  if (!positive(distance) || !positive(risk)) return 0;
  const q = risk / distance;
  if (!Number.isFinite(q)) return 0;
  // The tolerance keeps exact multiples (0.3 / 0.1 is 2.9999999999999996).
  return positive(step) ? clean(Math.floor(q / step + 1e-9) * step) : clean(q);
}

const roundTo = (v, step) => (positive(step) ? clean(Math.round(v / step) * step) : v);
/** Down (or up) to a multiple of `step`; the tolerance keeps exact multiples. */
const floorTo = (v, step) => (positive(step) ? clean(Math.floor(v / step + 1e-9) * step) : clean(v));
const ceilTo = (v, step) => (positive(step) ? clean(Math.ceil(v / step - 1e-9) * step) : clean(v));

const SIDES = ['buy', 'sell'];

function need(ok, message) {
  if (!ok) throw new TypeError(message);
}

function checkSide(side) {
  need(SIDES.includes(side), "'side' must be 'buy' or 'sell'");
}

function checkStep(step, name) {
  need(step === undefined || step === null || positive(step), `'${name}' must be a positive number`);
}

const DISTRIBUTIONS = ['flat', 'linear', 'geometric'];

/** `count` limit orders evenly spaced from `from` (nearest the market) to
 * `to`, sharing `total`. Quantities are rounded down; the remainder goes to the
 * farthest order. Orders that round to the same price are merged, empty ones
 * dropped. */
export function ladderOrders(o) {
  const { side, from, to, count, total, distribution = 'flat', ratio = 1.5, priceStep, quantityStep } = o ?? {};
  checkSide(side);
  need(positive(from) && positive(to), "'from' and 'to' must be positive prices");
  need(Number.isInteger(count) && count >= 1 && count <= 1000, "'count' must be an integer from 1 to 1000");
  need(positive(total), "'total' must be a positive number");
  need(DISTRIBUTIONS.includes(distribution), "'distribution' must be 'flat', 'linear' or 'geometric'");
  need(positive(ratio), "'ratio' must be a positive number");
  checkStep(priceStep, 'priceStep');
  checkStep(quantityStep, 'quantityStep');
  const weights = Array.from({ length: count }, (_, k) => (
    distribution === 'flat' ? 1 : distribution === 'linear' ? k + 1 : ratio ** k));
  const sum = weights.reduce((a, b) => a + b, 0);
  need(Number.isFinite(sum), "'ratio' is too large for 'count'");
  // Without a step the quantities are not rounded (rounding could exceed the total).
  const share = (v) => (positive(quantityStep) ? floorTo(v, quantityStep) : v);
  const quantities = weights.map((w) => share((total * w) / sum));
  let rest = total;
  for (let k = 0; k < count - 1; k++) rest -= quantities[k];
  quantities[count - 1] = Math.max(0, share(rest));
  const out = [];
  for (let k = 0; k < count; k++) {
    const price = roundTo(k === 0 ? from : k === count - 1 ? to : from + ((to - from) * k) / (count - 1), priceStep);
    const quantity = quantities[k];
    if (!positive(price) || !positive(quantity)) continue;
    const last = out[out.length - 1];
    if (last && last.price === price) last.quantity = clean(last.quantity + quantity);
    else out.push({ side, type: 'limit', price, quantity });
  }
  return out;
}

/** A trailing stop: `update(price)` returns the new stop when it moves, else
 * `null`. It only moves in the position's favour, and not before `activation`. */
export function trailingStop(o) {
  const { side, distance, percent, activation, priceStep } = o ?? {};
  checkSide(side);
  need(positive(distance) !== positive(percent) && (distance === undefined || percent === undefined),
    "give one of 'distance' and 'percent' as a positive number");
  need(percent === undefined || percent < 100, "'percent' must be less than 100");
  need(activation === undefined || positive(activation), "'activation' must be a positive price");
  need(o.stop === undefined || positive(o.stop), "'stop' must be a positive price");
  checkStep(priceStep, 'priceStep');
  const long = side === 'buy';
  let stop = o.stop ?? null;
  let active = activation === undefined;
  return {
    get stop() { return stop; },
    get active() { return active; },
    update(price) {
      if (!positive(price)) return null;
      if (!active) {
        if (long ? price < activation : price > activation) return null;
        active = true;
      }
      const gap = distance ?? (price * percent) / 100;
      // Away from the market, so rounding never brings the stop closer.
      const next = long ? floorTo(price - gap, priceStep) : ceilTo(price + gap, priceStep);
      if (!positive(next) || (stop !== null && (long ? next <= stop : next >= stop))) return null;
      stop = next;
      return stop;
    },
  };
}

/** Estimated liquidation price of a linear, isolated-margin position with one
 * maintenance rate and no fees; `null` when there is none. */
export function liquidationPrice(o) {
  const { side, entry, quantity, margin, maintenanceRate } = o ?? {};
  checkSide(side);
  need(positive(entry), "'entry' must be a positive price");
  need(positive(quantity), "'quantity' must be a positive number");
  need(positive(margin), "'margin' must be a positive number");
  need(typeof maintenanceRate === 'number' && maintenanceRate >= 0 && maintenanceRate < 1,
    "'maintenanceRate' must be at least 0 and less than 1");
  const p = side === 'buy'
    ? (entry - margin / quantity) / (1 - maintenanceRate)
    : (entry + margin / quantity) / (1 + maintenanceRate);
  return positive(p) ? clean(p) : null;
}

const ms = (t) => (t instanceof Date ? t.getTime() : typeof t === 'bigint' ? Number(t) : t);

/** Index of the last of the ascending `times` at or before `t`, or -1. */
function barOf(times, t) {
  let lo = 0;
  let hi = times.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (ms(times[mid]) <= t) lo = mid + 1;
    else hi = mid;
  }
  return lo - 1;
}

const sideText = (m) => `${m.side === 'buy' ? 'B' : 'S'} ${m.quantity}`;

/** Fills as `atPrice` markers, one per bar and side at the average price, for
 * the page to merge with its own markers and pass to `setMarkers`. */
export function tradeMarkers(fills, options = {}) {
  need(Array.isArray(fills), "'fills' must be an array");
  const { times, buyColor = '#26a69a', sellColor = '#ef5350', size, text = sideText } = options;
  need(times === undefined || (times != null && typeof times.length === 'number'), "'times' must be an array of times");
  need(size === undefined || (typeof size === 'number' && size >= 4 && size <= 64), "'size' must be 4–64");
  need(text === false || typeof text === 'function', "'text' must be a function or false");
  const groups = new Map();
  for (const f of fills) {
    checkSide(f?.side);
    const t = ms(f.time);
    need(Number.isFinite(t), "a fill's 'time' must be a time");
    need(positive(f.price) && positive(f.quantity), "a fill's 'price' and 'quantity' must be positive");
    let time = t;
    if (times) {
      const i = barOf(times, t);
      if (i < 0) continue;
      time = ms(times[i]);
    }
    const key = `${time}/${f.side}`;
    const g = groups.get(key);
    if (g) {
      g.fills.push(f);
      g.value += f.price * f.quantity;
      g.quantity += f.quantity;
    } else {
      groups.set(key, { time, side: f.side, fills: [f], value: f.price * f.quantity, quantity: f.quantity });
    }
  }
  const out = [];
  for (const g of groups.values()) {
    const info = { side: g.side, price: clean(g.value / g.quantity), quantity: clean(g.quantity), fills: g.fills };
    const buy = g.side === 'buy';
    const m = {
      time: g.time, position: 'atPrice', price: info.price, shape: buy ? 'arrowUp' : 'arrowDown',
      color: buy ? buyColor : sellColor, fills: g.fills,
    };
    const id = g.fills[0].id;
    if (Number.isSafeInteger(id) && id >= 0) m.id = id;
    if (size !== undefined) m.size = size;
    if (text) m.text = String(text(info));
    out.push(m);
  }
  // By time, buys before sells within a bar.
  return out.sort((a, b) => a.time - b.time || (a.shape === 'arrowUp' ? -1 : 1));
}

const TEXT = {
  long: 'Long', short: 'Short', quantity: 'Quantity', risk: 'Risk',
  placeOrder: 'Place order', placing: 'Placing…', failed: 'Order failed',
};

/** Canvases narrower than this (CSS px) have the ticket docked, not floating. */
const DOCK_BELOW = 480;
/** Room (CSS px) under the position for a label that does not fit inside. */
const LABEL_ROOM = 34;

function el(tag, style, parent) {
  const e = document.createElement(tag);
  Object.assign(e.style, style);
  parent?.append(e);
  return e;
}

/** A card beside the selected long/short position: side, quantity, risk and a
 * Place order button. On a narrow canvas it is docked under the chart. */
export function createTradeTicket(chart, series, options) {
  const { canvas, onPlaceOrder, priceStep, quantityStep, currency = '' } = options ?? {};
  if (!(canvas instanceof HTMLCanvasElement)) throw new TypeError("'canvas' must be the chart's canvas");
  if (typeof onPlaceOrder !== 'function') throw new TypeError("'onPlaceOrder' must be a function");
  const text = { ...TEXT, ...options.text };
  const drawings = chart.drawings;
  let risk = positive(options.risk) ? options.risk : null;
  /** Drawing id → whether its size follows the risk, and the anchors it was sized for. */
  const sizing = new Map();
  let shown = null;
  let busy = false;
  let raf = 0;
  let destroyed = false;

  const box = el('div', {
    position: 'absolute', left: '0', top: '0', display: 'none', flexDirection: 'column', gap: '8px',
    width: '216px', padding: '10px', borderRadius: '8px', zIndex: '3', boxSizing: 'border-box',
    font: '12px system-ui, sans-serif', color: '#d1d4dc', background: 'rgba(30, 34, 45, .96)',
    border: '1px solid #363a45', boxShadow: '0 6px 20px rgba(0, 0, 0, .45)',
  });
  box.className = 'ferrochart-ticket';
  const head = el('div', { display: 'flex', alignItems: 'center', gap: '8px' }, box);
  const body = el('div', { display: 'flex', flexDirection: 'column', gap: '8px' }, box);
  const side = el('strong', {
    padding: '2px 8px', borderRadius: '4px', fontSize: '11px', letterSpacing: '.04em', textTransform: 'uppercase',
  }, head);
  const prices = el('span', {
    marginLeft: 'auto', color: '#8b93a7', fontVariantNumeric: 'tabular-nums', overflow: 'hidden', textOverflow: 'ellipsis',
  }, head);
  const fields = el('div', { display: 'flex', gap: '8px', flex: '1', minWidth: '0' }, body);
  const field = (label, prefix) => {
    const l = el('label', { display: 'flex', flexDirection: 'column', gap: '4px', flex: '1', minWidth: '0', color: '#8b93a7' }, fields);
    l.append(label);
    const wrap = el('span', {
      display: 'flex', alignItems: 'center', gap: '2px', background: '#131722', border: '1px solid #363a45',
      borderRadius: '5px', padding: '0 6px', color: '#d1d4dc',
    }, l);
    const sign = el('span', { color: '#8b93a7' }, wrap);
    sign.textContent = prefix;
    const i = el('input', {
      width: '100%', minWidth: '0', font: 'inherit', fontVariantNumeric: 'tabular-nums', color: 'inherit',
      background: 'transparent', border: '0', outline: 'none', padding: '5px 0',
    }, wrap);
    i.addEventListener('focus', () => { wrap.style.borderColor = '#2962ff'; });
    i.addEventListener('blur', () => { wrap.style.borderColor = '#363a45'; });
    i.type = 'number';
    i.min = '0';
    i.step = 'any';
    return i;
  };
  const qtyInput = field(text.quantity, '');
  const riskInput = field(text.risk, currency);
  const button = el('button', {
    font: 'inherit', fontSize: '13px', fontWeight: '600', color: '#fff', border: '0', borderRadius: '5px',
    padding: '8px 10px', cursor: 'pointer', width: '100%',
  }, body);
  button.type = 'button';
  const error = el('span', { color: '#ef5350', overflowWrap: 'anywhere' }, box);
  error.setAttribute('role', 'alert');
  canvas.after(box);

  function read(id) {
    const d = id == null ? null : drawings.get(id);
    if (!d || (d.kind !== 'long_position' && d.kind !== 'short_position') || d.anchors.length < 3) return null;
    const [entry, target, stop] = d.anchors.map((a) => roundTo(a.price, priceStep));
    const long = d.kind === 'long_position';
    const valid = long ? target > entry && entry > stop : target < entry && entry < stop;
    return { d, long, entry, target, stop, valid, quantity: d.params?.quantity ?? 0 };
  }

  function setQuantity(id, p, quantity) {
    if (!positive(quantity) || quantity === p.quantity) return;
    // The currency first: one that is not allowed leaves the size alone.
    if (currency && p.d.params?.currency !== currency) drawings.setParam(id, 'currency', currency);
    drawings.setParam(id, 'quantity', quantity);
  }

  /** Sizes the position by the risk when its prices changed. A change of the
   * size alone (an undo) is left as it is, so undoing is not undone. */
  function resize(id, force) {
    const p = read(id);
    if (!p) return;
    const key = `${p.entry}/${p.stop}`;
    let s = sizing.get(id);
    if (!s) sizing.set(id, (s = { byRisk: risk !== null && !positive(p.quantity), key: null }));
    if (s.byRisk && risk !== null && (force || s.key !== key)) {
      s.key = key;
      setQuantity(id, p, riskQuantity({ entry: p.entry, stop: p.stop, risk, step: quantityStep }));
    }
    s.key = key;
  }

  /** An amount of money: at most two decimals. */
  const amount = (v) => (positive(v) ? String(Math.round(v * 100) / 100) : '');

  function draw() {
    const p = read(shown);
    if (!p) return hide();
    const color = p.long ? '#26a69a' : '#ef5350';
    side.textContent = p.long ? text.long : text.short;
    side.style.color = color;
    side.style.background = p.long ? 'rgba(38, 166, 154, .16)' : 'rgba(239, 83, 80, .16)';
    const rr = Math.abs(p.target - p.entry) / Math.abs(p.entry - p.stop);
    prices.textContent = Number.isFinite(rr) ? `${p.entry} · R:R ${rr.toFixed(2)}` : String(p.entry);
    button.style.background = color;
    if (document.activeElement !== qtyInput) qtyInput.value = positive(p.quantity) ? String(p.quantity) : '';
    if (document.activeElement !== riskInput) riskInput.value = amount(p.quantity * Math.abs(p.entry - p.stop));
    button.disabled = busy || !p.valid || !positive(p.quantity);
    button.style.opacity = button.disabled ? '0.5' : '1';
    button.style.cursor = button.disabled ? 'default' : 'pointer';
    button.textContent = busy ? text.placing : text.placeOrder;
    error.style.display = error.textContent ? '' : 'none';
    place(p);
  }

  let docked = null;

  /** One row over the canvas' width, or a card. */
  function dock(on) {
    if (docked === on) return;
    docked = on;
    Object.assign(body.style, { flexDirection: on ? 'row' : 'column', alignItems: on ? 'flex-end' : 'stretch' });
    Object.assign(button.style, { width: on ? 'auto' : '100%', whiteSpace: 'nowrap', minHeight: on ? '34px' : '' });
    if (!on) box.style.width = '216px';
    // Phones zoom the page into fields with smaller text.
    for (const i of [qtyInput, riskInput]) i.style.fontSize = on ? '16px' : 'inherit';
  }

  /** Under the canvas if its parent has room there, else over its bottom. */
  function placeDocked() {
    box.style.width = `${canvas.clientWidth}px`;
    const bottom = canvas.offsetTop + canvas.clientHeight;
    const room = (box.offsetParent?.clientHeight ?? 0) - bottom;
    const top = room >= box.offsetHeight ? bottom : bottom - box.offsetHeight;
    box.style.transform = `translate(${canvas.offsetLeft}px, ${top}px)`;
    box.style.visibility = 'visible';
  }

  function place(p) {
    dock(canvas.clientWidth < DOCK_BELOW);
    if (docked) return placeDocked();
    const ys = [p.target, p.stop].map((v) => series.priceToCoordinate(v));
    if (ys.some((y) => y === null)) {
      box.style.visibility = 'hidden';
      return;
    }
    const i = chart.indexOfTime(p.d.anchors[0].time);
    const x = i === null ? canvas.clientWidth / 2 : chart.logicalToCoordinate(i);
    const clamp = (v, hi) => Math.max(4, Math.min(v, hi - 4));
    const left = canvas.offsetLeft + clamp(x, canvas.clientWidth - box.offsetWidth);
    const top = canvas.offsetTop + clamp(Math.max(...ys) + LABEL_ROOM, canvas.clientHeight - box.offsetHeight);
    box.style.transform = `translate(${Math.round(left)}px, ${Math.round(top)}px)`;
    box.style.visibility = 'visible';
  }

  function tick() {
    raf = 0;
    if (shown === null || destroyed) return;
    draw();
    if (shown !== null) raf = requestAnimationFrame(tick);
  }

  function show(id) {
    if (!read(id)) return hide();
    if (shown !== id) error.textContent = '';
    shown = id;
    resize(id, false);
    box.style.display = 'flex';
    if (!raf) raf = requestAnimationFrame(tick);
  }

  function hide() {
    shown = null;
    box.style.display = 'none';
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  }

  async function submit() {
    const id = shown;
    const p = read(id);
    if (busy || !p || !p.valid || !positive(p.quantity)) return;
    const intent = {
      side: p.long ? 'buy' : 'sell', entry: p.entry, target: p.target, stop: p.stop, quantity: p.quantity, drawing: id,
    };
    busy = true;
    error.textContent = '';
    draw();
    try {
      await onPlaceOrder(intent);
    } catch (e) {
      if (shown === id) error.textContent = e?.message || text.failed;
    } finally {
      busy = false;
      if (!destroyed && shown !== null) draw();
    }
  }

  function editQuantity() {
    const p = read(shown);
    const q = roundTo(qtyInput.valueAsNumber, quantityStep);
    if (!p || !positive(q)) return;
    sizing.set(shown, { byRisk: false, key: `${p.entry}/${p.stop}` });
    setQuantity(shown, p, q);
  }

  function editRisk() {
    if (!positive(riskInput.valueAsNumber) || !read(shown)) return;
    risk = riskInput.valueAsNumber;
    sizing.set(shown, { byRisk: true, key: null });
    resize(shown, true);
  }

  // Keys typed in the fields are not the chart's (Delete removes drawings).
  const stopKeys = (e) => e.stopPropagation();
  const onSelected = ({ id }) => (id === null ? hide() : show(id));
  const onCreated = () => drawings.selected !== undefined && show(drawings.selected);
  const onModified = ({ id }) => {
    if (sizing.has(id)) resize(id, false);
    if (drawings.selected === id) show(id);
  };
  const onRemoved = ({ id }) => {
    sizing.delete(id);
    if (shown === id) hide();
  };
  qtyInput.addEventListener('change', editQuantity);
  riskInput.addEventListener('change', editRisk);
  button.addEventListener('click', submit);
  box.addEventListener('keydown', stopKeys);
  chart.on('drawingSelected', onSelected);
  chart.on('drawingCreated', onCreated);
  chart.on('drawingModified', onModified);
  chart.on('drawingRemoved', onRemoved);
  if (drawings.selected !== undefined) show(drawings.selected);

  return {
    element: box,
    destroy() {
      if (destroyed) return;
      destroyed = true;
      hide();
      chart.off('drawingSelected', onSelected);
      chart.off('drawingCreated', onCreated);
      chart.off('drawingModified', onModified);
      chart.off('drawingRemoved', onRemoved);
      box.remove();
    },
  };
}

const LINES = {
  order: { label: 'Order', color: '#2962ff', lineStyle: 'dashed', draggable: true },
  position: { label: 'Position', color: '#787b86', lineStyle: 'solid', draggable: false },
  takeProfit: { label: 'TP', color: '#26a69a', lineStyle: 'dashed', draggable: true },
  stopLoss: { label: 'SL', color: '#ef5350', lineStyle: 'dashed', draggable: true },
  liquidation: { label: 'Liq', color: '#ff9800', lineStyle: 'solid', draggable: false },
};

/** Lines of orders, positions, take profits and stops; dragging one asks the
 * page to modify it and puts it back if the page refuses. */
export function createTradingLines(chart, series, options = {}) {
  const { onModify, onError, priceStep = null } = options;
  /** Host id → { item, line, change }: `change` counts the page's own updates. */
  const lines = new Map();
  let destroyed = false;

  function lineOptions(item, pending) {
    const k = LINES[item.kind];
    const title = item.title ?? (item.quantity === undefined ? k.label : `${k.label} ${item.quantity}`);
    return {
      price: item.price,
      color: item.color ?? k.color,
      lineStyle: k.lineStyle,
      title: pending ? `${title} …` : title,
      // Nothing to ask when the page takes no changes; not while one is pending.
      draggable: !pending && typeof onModify === 'function' && (item.draggable ?? k.draggable),
      priceStep,
    };
  }

  function check(item) {
    if (!Object.hasOwn(LINES, item.kind)) throw new TypeError(`unknown kind '${item.kind}'`);
    if (!Number.isFinite(item.price)) throw new TypeError("'price' must be finite");
  }

  async function dropped({ id: lineId, phase, from, price }) {
    if (phase !== 'dropped') return;
    const entry = [...lines.values()].find((e) => e.line.id === lineId);
    if (!entry) return;
    const { item } = entry;
    const change = ++entry.change;
    entry.item = { ...item, price };
    entry.line.applyOptions(lineOptions(entry.item, true));
    let accepted = false;
    try {
      accepted = (await onModify({ id: item.id, kind: item.kind, from, price })) !== false;
    } catch (e) {
      onError?.(e, item.id);
    }
    // Removed, or the page set it meanwhile: its state stands.
    if (destroyed || lines.get(item.id) !== entry || entry.change !== change) return;
    if (!accepted) entry.item = { ...entry.item, price: from };
    entry.line.applyOptions(lineOptions(entry.item, false));
  }
  chart.on('priceLineDrag', dropped);

  return {
    /** Adds a line, or replaces the one with the same id. */
    set(item) {
      if (destroyed) throw new Error('the trading lines were destroyed');
      check(item);
      const entry = lines.get(item.id);
      if (entry) {
        entry.change++;
        entry.item = { ...item };
        entry.line.applyOptions(lineOptions(item, false));
      } else {
        lines.set(item.id, { item: { ...item }, line: series.createPriceLine(lineOptions(item, false)), change: 0 });
      }
    },
    get(id) {
      const e = lines.get(id);
      return e ? { ...e.item } : undefined;
    },
    ids: () => [...lines.keys()],
    remove(id) {
      const e = lines.get(id);
      if (!e) return false;
      lines.delete(id);
      e.line.remove();
      return true;
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      chart.off('priceLineDrag', dropped);
      for (const e of lines.values()) {
        try { e.line.remove(); } catch { /* removed with its series or chart */ }
      }
      lines.clear();
    },
  };
}

const MENU_TEXT = {
  buyLimit: 'Buy limit', sellLimit: 'Sell limit', buyStop: 'Buy stop', sellStop: 'Sell stop',
  add: 'Order at this price', failed: 'Order failed',
};

const decimals = (step) => (positive(step) ? Math.max(0, -Math.floor(Math.log10(step) + 1e-9)) : null);
/** Prices as text: with the step's decimals, else 6 significant digits. */
const formatter = (step, own) => own ?? ((p) => (decimals(step) === null ? String(Number(p.toPrecision(6))) : p.toFixed(decimals(step))));

/** Rectangle of the main pane's plot, from an overlay layer (`null` until drawn). */
function plotRect(chart) {
  const box = { rect: null };
  box.id = chart.addLayer({ position: 'overlay', pane: chart.mainPane, build: (ctx) => { box.rect = ctx.rect; return []; } });
  return box;
}

const inside = (r, x, y) => r && x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height;

/** Keyboard of a list of buttons: arrows move, Escape closes. */
function menuKeys(items, close) {
  return (e) => {
    e.stopPropagation();
    const list = items().filter((b) => !b.disabled);
    const i = list.indexOf(document.activeElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const n = list.length;
      if (n) list[(i + (e.key === 'ArrowDown' ? 1 : n - 1) + n) % n].focus();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  };
}

/** A "+" at the crosshair beside the price axis, and a menu of limit and stop
 * orders at that price, also opened by a right click on the plot. */
export function createOrderButton(chart, series, options) {
  const { canvas, lastPrice, onOrder, priceStep } = options ?? {};
  need(canvas instanceof HTMLCanvasElement, "'canvas' must be the chart's canvas");
  need(typeof lastPrice === 'function', "'lastPrice' must be a function");
  need(typeof onOrder === 'function', "'onOrder' must be a function");
  need(positive(options.quantity) || typeof options.quantity === 'function', "'quantity' must be a positive number or a function");
  checkStep(priceStep, 'priceStep');
  const text = { ...MENU_TEXT, ...options.text };
  const format = formatter(priceStep, options.formatPrice);
  const quantity = () => {
    const q = typeof options.quantity === 'function' ? options.quantity() : options.quantity;
    return positive(q) ? q : null;
  };
  const plot = plotRect(chart);
  let destroyed = false;
  let busy = false;
  let leave = 0;
  let overPlus = false;
  let plusPrice = null;
  let opened = null;

  const plus = el('button', {
    position: 'absolute', left: '0', top: '0', display: 'none', width: '18px', height: '18px', padding: '0',
    border: '1px solid #2962ff', borderRadius: '4px', background: 'rgba(19, 23, 34, .9)', color: '#d1d4dc',
    font: '600 14px/16px system-ui, sans-serif', cursor: 'pointer', zIndex: '3',
  });
  plus.type = 'button';
  plus.textContent = '+';
  plus.className = 'ferrochart-order-plus';
  plus.setAttribute('aria-label', text.add);
  plus.setAttribute('aria-haspopup', 'menu');
  const menu = el('div', {
    position: 'absolute', left: '0', top: '0', display: 'none', flexDirection: 'column', minWidth: '168px', padding: '4px',
    font: '12px system-ui, sans-serif', color: '#d1d4dc', background: 'rgba(30, 34, 45, .98)', border: '1px solid #363a45',
    borderRadius: '6px', boxShadow: '0 6px 20px rgba(0, 0, 0, .45)', zIndex: '4', boxSizing: 'border-box',
  });
  menu.className = 'ferrochart-order-menu';
  menu.setAttribute('role', 'menu');
  const error = el('span', { color: '#ef5350', padding: '4px 8px', display: 'none', overflowWrap: 'anywhere' }, menu);
  error.setAttribute('role', 'alert');
  canvas.after(plus, menu);

  /** The two orders that make sense at `price`. */
  function choices(price) {
    const last = lastPrice();
    if (!positive(last)) return [];
    if (price < last) return [['buy', 'limit', text.buyLimit], ['sell', 'stop', text.sellStop]];
    if (price > last) return [['sell', 'limit', text.sellLimit], ['buy', 'stop', text.buyStop]];
    return [['buy', 'limit', text.buyLimit], ['sell', 'limit', text.sellLimit]];
  }

  const items = () => [...menu.querySelectorAll('button')];

  function close(focusPlus) {
    if (!opened) return;
    opened = null;
    menu.style.display = 'none';
    if (focusPlus && plus.style.display !== 'none') plus.focus();
  }

  /** Opens the menu at `price`, with its top left near (x, y) in canvas px. */
  function open(price, x, y) {
    price = roundTo(price, priceStep);
    const cs = choices(price);
    if (!positive(price) || !cs.length) return false;
    for (const b of items()) b.remove();
    const q = quantity();
    for (const [side, type, label] of cs) {
      const b = el('button', {
        display: 'flex', justifyContent: 'space-between', gap: '12px', padding: '7px 8px', border: '0', borderRadius: '4px',
        background: 'transparent', color: side === 'buy' ? '#26a69a' : '#ef5350', font: 'inherit', textAlign: 'left', cursor: 'pointer',
        outline: 'none',
      });
      b.type = 'button';
      b.setAttribute('role', 'menuitem');
      const name = el('span', {}, b);
      name.textContent = label;
      const at = el('span', { color: '#8b93a7', fontVariantNumeric: 'tabular-nums' }, b);
      at.textContent = q === null ? format(price) : `${q} @ ${format(price)}`;
      b.disabled = q === null;
      b.style.opacity = b.disabled ? '0.5' : '1';
      b.addEventListener('pointerenter', () => { b.style.background = '#2a2e39'; });
      b.addEventListener('pointerleave', () => { b.style.background = 'transparent'; });
      b.addEventListener('focus', () => { b.style.background = '#2a2e39'; b.style.boxShadow = 'inset 2px 0 0 #2962ff'; });
      b.addEventListener('blur', () => { b.style.background = 'transparent'; b.style.boxShadow = 'none'; });
      b.addEventListener('click', () => send({ side, type, price, quantity: q }));
      menu.insertBefore(b, error);
    }
    error.textContent = '';
    error.style.display = 'none';
    opened = { price };
    menu.style.display = 'flex';
    // Inside the plot, left of the price axis.
    const r = plot.rect ?? { x: 0, y: 0, width: canvas.clientWidth, height: canvas.clientHeight };
    const left = Math.max(r.x + 4, Math.min(x, r.x + r.width - menu.offsetWidth - 4));
    const top = Math.max(r.y + 4, Math.min(y, r.y + r.height - menu.offsetHeight - 4));
    menu.style.transform = `translate(${Math.round(canvas.offsetLeft + left)}px, ${Math.round(canvas.offsetTop + top)}px)`;
    items().find((b) => !b.disabled)?.focus();
    return true;
  }

  async function send(intent) {
    if (busy || intent.quantity === null) return;
    busy = true;
    for (const b of items()) b.disabled = true;
    try {
      await onOrder(intent);
      if (!destroyed) close(false);
    } catch (e) {
      if (!destroyed && opened) {
        error.textContent = e?.message || text.failed;
        error.style.display = '';
      }
    } finally {
      busy = false;
      if (!destroyed) for (const b of items()) b.disabled = quantity() === null;
    }
  }

  function hidePlus() {
    leave = 0;
    if (overPlus || opened || plus.matches(':hover')) return;
    plus.style.display = 'none';
    plusPrice = null;
  }

  const onCrosshair = ({ point }) => {
    if (destroyed) return;
    const r = plot.rect;
    // A touch crosshair has no pointer position: its height is the price's.
    const py = point && (point.y ?? series.priceToCoordinate(point.price));
    if (!point || point.pane !== chart.mainPane || py == null || !inside(r, point.x ?? r.x, py)
      || !positive(point.price) || !choices(roundTo(point.price, priceStep)).length) {
      if (!leave) leave = setTimeout(hidePlus, 150);
      return;
    }
    clearTimeout(leave);
    leave = 0;
    if (opened) return;
    plusPrice = point.price;
    plus.style.display = 'block';
    const x = canvas.offsetLeft + r.x + r.width - 20;
    const y = canvas.offsetTop + Math.max(r.y, Math.min(py - 9, r.y + r.height - 18));
    plus.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
  };

  const onPlus = () => {
    if (opened) return close(true);
    if (plusPrice === null) return;
    const r = plot.rect;
    const y = series.priceToCoordinate(roundTo(plusPrice, priceStep)) ?? 0;
    open(plusPrice, r ? r.x + r.width - 24 - menu.offsetWidth : 0, y);
    // Its width is known once shown: place it again left of the "+".
    if (opened && r) open(plusPrice, r.x + r.width - 24 - menu.offsetWidth, y);
  };

  const onContextMenu = (e) => {
    const b = canvas.getBoundingClientRect();
    const x = e.clientX - b.left;
    const y = e.clientY - b.top;
    // Only on empty plot: on a drawing, a price line or an axis the core shows another cursor.
    if (!inside(plot.rect, x, y) || canvas.style.cursor !== 'crosshair') return;
    const price = series.coordinateToPrice(y);
    if (price !== null && open(price, x, y)) e.preventDefault();
  };

  const onDown = (e) => {
    if (opened && !menu.contains(e.target) && e.target !== plus) close(false);
  };
  // The user's pan starts with a press (onDown); a zoom with the wheel. New
  // bars also move the view, so `visibleRangeChanged` would close it under the user.
  const onWheel = () => close(false);
  const onPlusEnter = () => { overPlus = true; clearTimeout(leave); leave = 0; };
  const onPlusLeave = () => { overPlus = false; if (!leave) leave = setTimeout(hidePlus, 150); };
  const keys = menuKeys(items, () => close(true));
  const stopKeys = (e) => e.stopPropagation();

  plus.addEventListener('click', onPlus);
  plus.addEventListener('pointerenter', onPlusEnter);
  plus.addEventListener('pointerleave', onPlusLeave);
  plus.addEventListener('keydown', stopKeys);
  menu.addEventListener('keydown', keys);
  canvas.addEventListener('contextmenu', onContextMenu);
  document.addEventListener('pointerdown', onDown, true);
  chart.on('crosshairMove', onCrosshair);
  canvas.addEventListener('wheel', onWheel, { passive: true });

  return {
    plus,
    menu,
    /** Opens the menu at a price (e.g. from your own button); `false` when there is nothing to offer. */
    open(price) {
      need(positive(price), "'price' must be a positive price");
      const r = plot.rect ?? { x: 0, width: canvas.clientWidth };
      return open(price, r.x + r.width / 2, series.priceToCoordinate(price) ?? 0);
    },
    close: () => close(false),
    destroy() {
      if (destroyed) return;
      destroyed = true;
      clearTimeout(leave);
      chart.off('crosshairMove', onCrosshair);
      canvas.removeEventListener('wheel', onWheel);
      canvas.removeEventListener('contextmenu', onContextMenu);
      document.removeEventListener('pointerdown', onDown, true);
      try { chart.removeLayer(plot.id); } catch { /* removed with the chart */ }
      plus.remove();
      menu.remove();
    },
  };
}

const QUICK_TEXT = { buy: 'Buy', sell: 'Sell', confirm: 'Confirm', quantity: 'Quantity', spread: 'Spread', failed: 'Order failed' };

/** Buy and sell buttons at market over the chart's top left, with the spread
 * and a quantity; prices come from `setQuote`. */
export function createQuickTrade(chart, options) {
  const { canvas, onOrder, quantityStep, priceStep, confirm = true } = options ?? {};
  need(canvas instanceof HTMLCanvasElement, "'canvas' must be the chart's canvas");
  need(typeof onOrder === 'function', "'onOrder' must be a function");
  need(options.quantity === undefined || positive(options.quantity), "'quantity' must be a positive number");
  checkStep(quantityStep, 'quantityStep');
  checkStep(priceStep, 'priceStep');
  const text = { ...QUICK_TEXT, ...options.text };
  const format = formatter(priceStep, options.formatPrice);
  const plot = plotRect(chart);
  let quote = null;
  let quantity = options.quantity ?? null;
  let armed = null;
  let disarm = 0;
  let busy = false;
  let destroyed = false;

  const box = el('div', {
    position: 'absolute', left: '0', top: '0', display: 'flex', flexDirection: 'column', gap: '4px', padding: '4px',
    font: '12px system-ui, sans-serif', color: '#d1d4dc', background: 'rgba(30, 34, 45, .92)', border: '1px solid #363a45',
    borderRadius: '6px', zIndex: '3', boxSizing: 'border-box',
  });
  box.className = 'ferrochart-quick-trade';
  box.setAttribute('role', 'group');
  const row = el('div', { display: 'flex', alignItems: 'stretch', gap: '4px' }, box);
  const side = (s) => {
    const b = el('button', {
      display: 'flex', flexDirection: 'column', alignItems: 'center', minWidth: '64px', padding: '4px 8px', border: '0',
      borderRadius: '4px', color: '#fff', font: 'inherit', cursor: 'pointer', background: s === 'buy' ? '#26a69a' : '#ef5350',
    }, row);
    b.type = 'button';
    const label = el('span', { fontSize: '11px', opacity: '.9' }, b);
    const price = el('strong', { fontVariantNumeric: 'tabular-nums', fontSize: '13px' }, b);
    return { b, label, price };
  };
  const sell = side('sell');
  const mid = el('div', { display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', gap: '2px', minWidth: '0' }, row);
  const qty = el('input', {
    width: '64px', font: 'inherit', fontVariantNumeric: 'tabular-nums', textAlign: 'center', color: 'inherit',
    background: '#131722', border: '1px solid #363a45', borderRadius: '4px', padding: '3px 2px', boxSizing: 'border-box',
  }, mid);
  qty.type = 'number';
  qty.min = '0';
  qty.step = 'any';
  qty.setAttribute('aria-label', text.quantity);
  const spread = el('span', { color: '#8b93a7', fontSize: '11px', fontVariantNumeric: 'tabular-nums' }, mid);
  const buy = side('buy');
  const error = el('span', { color: '#ef5350', display: 'none', overflowWrap: 'anywhere', maxWidth: '220px' }, box);
  error.setAttribute('role', 'alert');
  canvas.after(box);

  function draw() {
    if (destroyed) return;
    const ok = quote !== null && quantity !== null && !busy;
    for (const [s, p] of [[sell, quote?.bid], [buy, quote?.ask]]) {
      const name = s === buy ? 'buy' : 'sell';
      s.label.textContent = armed === name ? text.confirm : text[name];
      s.price.textContent = p === undefined ? '—' : format(p);
      s.b.disabled = !ok;
      s.b.style.opacity = ok ? '1' : '0.5';
      s.b.style.cursor = ok ? 'pointer' : 'default';
      s.b.style.outline = armed === name ? '2px solid #fff' : 'none';
      s.b.setAttribute('aria-label', `${s.label.textContent} ${s.price.textContent}`);
    }
    spread.textContent = quote ? `${text.spread} ${format(clean(quote.ask - quote.bid))}` : '';
    if (document.activeElement !== qty) qty.value = quantity === null ? '' : String(quantity);
    place();
  }

  function place() {
    const r = plot.rect ?? { x: 0, y: 0, width: canvas.clientWidth };
    box.style.maxWidth = `${Math.max(120, r.width - 8)}px`;
    box.style.transform = `translate(${Math.round(canvas.offsetLeft + r.x + 4)}px, ${Math.round(canvas.offsetTop + r.y + 4)}px)`;
  }

  function cancel() {
    clearTimeout(disarm);
    disarm = 0;
    if (armed === null) return;
    armed = null;
    draw();
  }

  async function press(name) {
    if (busy || quote === null || quantity === null) return;
    error.style.display = 'none';
    if (confirm && armed !== name) {
      armed = name;
      clearTimeout(disarm);
      disarm = setTimeout(cancel, 3000);
      return draw();
    }
    cancel();
    busy = true;
    draw();
    try {
      await onOrder({ side: name, type: 'market', quantity });
    } catch (e) {
      if (!destroyed) {
        error.textContent = e?.message || text.failed;
        error.style.display = '';
      }
    } finally {
      busy = false;
      draw();
    }
  }

  const onQty = () => {
    const q = floorTo(qty.valueAsNumber, quantityStep);
    if (positive(q)) quantity = q;
    qty.value = quantity === null ? '' : String(quantity);
    draw();
  };
  const onKey = (e) => e.stopPropagation();
  // On the document: Safari does not focus buttons that are clicked.
  const onEscape = (e) => e.key === 'Escape' && armed !== null && cancel();
  const onSell = () => press('sell');
  const onBuy = () => press('buy');
  sell.b.addEventListener('click', onSell);
  buy.b.addEventListener('click', onBuy);
  qty.addEventListener('change', onQty);
  box.addEventListener('keydown', onKey);
  document.addEventListener('keydown', onEscape, true);
  const ro = typeof ResizeObserver === 'function' ? new ResizeObserver(() => place()) : null;
  ro?.observe(canvas);
  // The plot's rectangle is known after the first frame.
  requestAnimationFrame(() => requestAnimationFrame(draw));
  draw();

  return {
    element: box,
    /** Best bid and ask; `null` (or prices that are not positive) disables the buttons. */
    setQuote(q) {
      quote = q && positive(q.bid) && positive(q.ask) ? { bid: q.bid, ask: q.ask } : null;
      draw();
    },
    get quantity() { return quantity; },
    set quantity(q) {
      need(positive(q), "'quantity' must be a positive number");
      quantity = floorTo(q, quantityStep) || null;
      draw();
    },
    destroy() {
      if (destroyed) return;
      destroyed = true;
      clearTimeout(disarm);
      document.removeEventListener('keydown', onEscape, true);
      ro?.disconnect();
      try { chart.removeLayer(plot.id); } catch { /* removed with the chart */ }
      box.remove();
    },
  };
}
