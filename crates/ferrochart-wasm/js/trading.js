// Chart trading tools for @ferrochart/core: size a position by risk, place it
// from the chart, and drag order lines.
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
