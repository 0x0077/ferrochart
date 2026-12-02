// Unit and property tests of the pure functions of @ferrochart/core/trading
// and of the line trigger (@ferrochart/core/trading-trigger, on a stand-in chart).
// No browser needed:
//
//   node tests/web/trading-unit.mjs
import { ladderOrders, trailingStop, liquidationPrice, tradeMarkers, riskQuantity } from '../../crates/ferrochart-wasm/js/trading.js';
import { createLineTrigger, logicalIndexOf } from '../../crates/ferrochart-wasm/js/trading-trigger.js';

let failed = 0;
let passed = 0;
function check(name, ok, detail = '') {
  if (ok) passed++;
  else {
    failed++;
    console.log(`FAIL ${name} ${detail}`);
  }
}
const throws = (f) => { try { f(); return false; } catch (e) { return e instanceof TypeError; } };
const near = (a, b, eps = 1e-9) => Math.abs(a - b) <= eps * Math.max(1, Math.abs(b));
const sum = (os) => os.reduce((a, o) => a + o.quantity, 0);
const json = (v) => JSON.stringify(v);

// A seeded generator (mulberry32), so failures repeat.
function rng(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ladderOrders
{
  const flat = ladderOrders({ side: 'buy', from: 100, to: 96, count: 5, total: 10 });
  check('ladder flat', json(flat) === json([100, 99, 98, 97, 96].map((price) => ({ side: 'buy', type: 'limit', price, quantity: 2 }))), json(flat));
  const lin = ladderOrders({ side: 'sell', from: 101, to: 104, count: 4, total: 10, distribution: 'linear' });
  check('ladder linear', json(lin.map((o) => o.quantity)) === '[1,2,3,4]' && lin[0].side === 'sell', json(lin));
  const geo = ladderOrders({ side: 'buy', from: 100, to: 90, count: 3, total: 19, distribution: 'geometric', ratio: 1.5 });
  check('ladder geometric', json(geo.map((o) => o.quantity)) === '[4,6,9]', json(geo));
  const rem = ladderOrders({ side: 'buy', from: 10, to: 8, count: 3, total: 1, quantityStep: 0.1 });
  check('ladder remainder to the farthest', json(rem.map((o) => o.quantity)) === '[0.3,0.3,0.4]', json(rem));
  const merged = ladderOrders({ side: 'buy', from: 100, to: 99.4, count: 5, total: 5, priceStep: 0.5 });
  check('ladder merges equal prices', json(merged.map((o) => [o.price, o.quantity])) === '[[100,2],[99.5,3]]', json(merged));
  const small = ladderOrders({ side: 'buy', from: 100, to: 90, count: 4, total: 2, quantityStep: 1 });
  check('ladder drops empty orders', json(small.map((o) => o.quantity)) === '[2]' && small[0].price === 90, json(small));
  check('ladder one order', json(ladderOrders({ side: 'buy', from: 5, to: 1, count: 1, total: 3 })) === json([{ side: 'buy', type: 'limit', price: 5, quantity: 3 }]));
  check('ladder clean prices', ladderOrders({ side: 'buy', from: 0.3, to: 0.1, count: 3, total: 3 }).every((o) => String(o.price).length <= 4));
  const bad = [
    { side: 'long', from: 1, to: 2, count: 2, total: 1 },
    { side: 'buy', from: NaN, to: 2, count: 2, total: 1 },
    { side: 'buy', from: 1, to: -2, count: 2, total: 1 },
    { side: 'buy', from: 1, to: 2, count: 0, total: 1 },
    { side: 'buy', from: 1, to: 2, count: 1001, total: 1 },
    { side: 'buy', from: 1, to: 2, count: 2.5, total: 1 },
    { side: 'buy', from: 1, to: 2, count: 2, total: 0 },
    { side: 'buy', from: 1, to: 2, count: 2, total: Infinity },
    { side: 'buy', from: 1, to: 2, count: 2, total: 1, distribution: 'random' },
    { side: 'buy', from: 1, to: 2, count: 2, total: 1, priceStep: -1 },
    { side: 'buy', from: 1, to: 2, count: 2, total: 1, quantityStep: NaN },
    { side: 'buy', from: 1, to: 2, count: 1000, total: 1, distribution: 'geometric', ratio: 10 },
  ];
  check('ladder rejects bad options', bad.every((o) => throws(() => ladderOrders(o))) && throws(() => ladderOrders()));

  // Properties: never more than the total, at most `count` orders, prices
  // between the ends and strictly in order, quantities multiples of the step.
  const r = rng(1);
  let bads = 0;
  for (let n = 0; n < 2000; n++) {
    const steps = [undefined, 0.001, 0.01, 0.1, 1, 0.25];
    const from = 1 + r() * 1000;
    const to = from * (0.5 + r());
    const o = {
      side: r() < 0.5 ? 'buy' : 'sell', from, to, count: 1 + Math.floor(r() * 60), total: r() * 100 + 1e-6,
      distribution: ['flat', 'linear', 'geometric'][Math.floor(r() * 3)], ratio: 0.5 + r() * 1.5,
      priceStep: steps[Math.floor(r() * steps.length)], quantityStep: steps[Math.floor(r() * steps.length)],
    };
    const os = ladderOrders(o);
    const [lo, hi] = [Math.min(from, to), Math.max(from, to)];
    const slack = o.priceStep ?? 0;
    const ok = sum(os) <= o.total * (1 + 1e-12) && os.length <= o.count
      && os.every((x) => x.quantity > 0 && x.price >= lo - slack && x.price <= hi + slack)
      && os.every((x, i) => i === 0 || (from >= to ? x.price < os[i - 1].price : x.price > os[i - 1].price))
      && (!o.quantityStep || os.every((x) => near(Math.round(x.quantity / o.quantityStep) * o.quantityStep, x.quantity)))
      // Without a quantity step everything is used.
      && (o.quantityStep || near(sum(os), o.total, 1e-9));
    if (!ok && bads++ < 3) console.log(json(o), json(os));
  }
  check('ladder properties (2000 random)', bads === 0, `${bads} bad`);
}

// trailingStop
{
  const t = trailingStop({ side: 'buy', distance: 2 });
  const got = [100, 101, 100.5, 103, 99, 104].map((p) => t.update(p));
  check('trail long', json(got) === '[98,99,null,101,null,102]' && t.stop === 102 && t.active, json(got));
  const s = trailingStop({ side: 'sell', percent: 10, stop: 120 });
  const sg = [100, 110, 90, 95].map((p) => s.update(p));
  check('trail short in percent', json(sg) === '[110,null,99,null]' && s.stop === 99, json(sg));
  const a = trailingStop({ side: 'buy', distance: 1, activation: 105, stop: 95 });
  const ag = [100, 104.9, 105, 104, 107].map((p) => a.update(p));
  check('trail activation', json(ag) === '[null,null,104,null,106]', json(ag));
  const st = trailingStop({ side: 'buy', distance: 0.3, priceStep: 0.5 });
  const sh = trailingStop({ side: 'sell', distance: 0.3, priceStep: 0.5 });
  check('trail rounds away from the market', st.update(10.1) === 9.5 && sh.update(10.1) === 10.5 && st.update(10) === null);
  const n = trailingStop({ side: 'buy', distance: 1 });
  check('trail ignores bad prices', [NaN, Infinity, -1, 0, '5'].every((p) => n.update(p) === null) && n.stop === null);
  check('trail no stop below zero', trailingStop({ side: 'buy', distance: 10 }).update(5) === null);
  const badTrail = [
    { side: 'buy' }, { side: 'buy', distance: 1, percent: 1 }, { side: 'buy', distance: -1 }, { side: 'buy', percent: 100 },
    { side: 'up', distance: 1 }, { side: 'buy', distance: 1, activation: 0 }, { side: 'buy', distance: 1, stop: NaN },
    { side: 'buy', distance: 1, priceStep: 0 }, { side: 'buy', distance: 1, percent: -1 },
  ];
  check('trail rejects bad options', badTrail.every((o) => throws(() => trailingStop(o))));

  // Properties: the stop only moves in the position's favour, stays on the far
  // side of the price that moved it, and never moves before activation.
  const r = rng(2);
  let bads = 0;
  for (let n = 0; n < 500; n++) {
    const side = r() < 0.5 ? 'buy' : 'sell';
    const o = { side, priceStep: [undefined, 0.01, 0.5][Math.floor(r() * 3)], activation: r() < 0.5 ? 90 + r() * 20 : undefined };
    if (r() < 0.5) o.distance = r() * 5 + 0.01;
    else o.percent = r() * 5 + 0.01;
    const t = trailingStop(o);
    let p = 100;
    let prev = null;
    let ok = true;
    for (let k = 0; k < 300; k++) {
      p = Math.max(1, p + (r() - 0.5) * 2);
      const wasActive = t.active;
      const v = t.update(p);
      if (v !== null) {
        if (prev !== null && (side === 'buy' ? v <= prev : v >= prev)) ok = false;
        if (side === 'buy' ? v >= p : v <= p) ok = false;
        if (!wasActive && o.activation !== undefined && (side === 'buy' ? p < o.activation : p > o.activation)) ok = false;
        prev = v;
      }
      if (t.stop !== prev) ok = false;
    }
    if (!ok && bads++ < 3) console.log(json(o));
  }
  check('trail properties (500 random walks)', bads === 0, `${bads} bad`);
}

// liquidationPrice
{
  // 10x long: 1 unit at 100 with 10 margin; 0.5% maintenance.
  const l = liquidationPrice({ side: 'buy', entry: 100, quantity: 1, margin: 10, maintenanceRate: 0.005 });
  check('liquidation long', near(l, 90 / 0.995), l);
  const s = liquidationPrice({ side: 'sell', entry: 100, quantity: 2, margin: 20, maintenanceRate: 0.005 });
  check('liquidation short', near(s, 110 / 1.005), s);
  check('liquidation none', liquidationPrice({ side: 'buy', entry: 100, quantity: 1, margin: 100, maintenanceRate: 0 }) === null
    && liquidationPrice({ side: 'buy', entry: 100, quantity: 1, margin: 150, maintenanceRate: 0.01 }) === null);
  // At the price, equity equals the maintenance margin.
  const eq = (side, entry, q, m, rate) => {
    const p = liquidationPrice({ side, entry, quantity: q, margin: m, maintenanceRate: rate });
    const pnl = side === 'buy' ? q * (p - entry) : q * (entry - p);
    return near(m + pnl, rate * q * p, 1e-6);
  };
  check('liquidation equity = maintenance', eq('buy', 50000, 0.2, 1000, 0.004) && eq('sell', 3000, 3, 900, 0.01) && eq('sell', 1, 1000, 50, 0));
  const badLiq = [
    { side: 'buy', entry: 0, quantity: 1, margin: 1, maintenanceRate: 0 },
    { side: 'buy', entry: 1, quantity: -1, margin: 1, maintenanceRate: 0 },
    { side: 'buy', entry: 1, quantity: 1, margin: 0, maintenanceRate: 0 },
    { side: 'buy', entry: 1, quantity: 1, margin: 1, maintenanceRate: 1 },
    { side: 'buy', entry: 1, quantity: 1, margin: 1, maintenanceRate: -0.1 },
    { side: 'buy', entry: 1, quantity: 1, margin: 1 },
    { side: 'x', entry: 1, quantity: 1, margin: 1, maintenanceRate: 0 },
  ];
  check('liquidation rejects bad options', badLiq.every((o) => throws(() => liquidationPrice(o))));
}

// tradeMarkers
{
  const times = [0, 60_000, 120_000, 180_000];
  const fills = [
    { id: 7, time: 61_000, price: 10, quantity: 1, side: 'buy' },
    { id: 8, time: 119_999, price: 13, quantity: 2, side: 'buy' },
    { id: 'x', time: 70_000, price: 11, quantity: 1, side: 'sell' },
    { time: new Date(200_000), price: 9, quantity: 0.5, side: 'sell' },
    { time: -5, price: 9, quantity: 1, side: 'buy' },
  ];
  const m = tradeMarkers(fills, { times });
  check('markers per bar and side', m.length === 3
    && m[0].time === 60_000 && m[0].shape === 'arrowUp' && m[0].price === 12 && m[0].id === 7 && m[0].fills.length === 2 && m[0].text === 'B 3'
    && m[1].time === 60_000 && m[1].shape === 'arrowDown' && m[1].id === undefined && m[1].color === '#ef5350'
    && m[2].time === 180_000 && m[2].text === 'S 0.5' && m.every((x) => x.position === 'atPrice'), json(m));
  const raw = tradeMarkers(fills.slice(0, 2), { text: false, size: 12, buyColor: '#00f' });
  check('markers without times', raw.length === 2 && raw[0].time === 61_000 && raw[0].text === undefined && raw[0].size === 12 && raw[0].color === '#00f');
  const custom = tradeMarkers([{ time: 1n, price: 2, quantity: 3, side: 'sell' }], { text: (i) => `${i.side} ${i.price}x${i.quantity}` });
  check('markers custom text, bigint time', custom[0].text === 'sell 2x3' && custom[0].time === 1);
  check('markers of nothing', json(tradeMarkers([])) === '[]');
  const badM = [
    () => tradeMarkers(null), () => tradeMarkers([{ time: 1, price: 1, quantity: 1, side: 'long' }]),
    () => tradeMarkers([{ time: NaN, price: 1, quantity: 1, side: 'buy' }]), () => tradeMarkers([{ time: 1, price: 0, quantity: 1, side: 'buy' }]),
    () => tradeMarkers([], { size: 100 }), () => tradeMarkers([], { text: 'B' }), () => tradeMarkers([], { times: 5 }),
  ];
  check('markers reject bad input', badM.every(throws));

  // Properties: no fill lands on a later bar (no future data), quantities and
  // values add up, and the average lies between the fills' prices.
  const r = rng(3);
  let bads = 0;
  for (let n = 0; n < 300; n++) {
    const bars = Array.from({ length: 1 + Math.floor(r() * 50) }, (_, i) => i * 60_000);
    const fs = Array.from({ length: Math.floor(r() * 80) }, () => ({
      time: Math.floor((r() * 1.1 - 0.05) * bars.length * 60_000), price: 1 + r() * 100, quantity: 0.1 + r() * 5, side: r() < 0.5 ? 'buy' : 'sell',
    }));
    const ms = tradeMarkers(fs, { times: bars });
    const kept = fs.filter((f) => f.time >= 0);
    let ok = near(ms.reduce((a, x) => a + x.fills.length, 0), kept.length);
    for (const x of ms) {
      const q = x.fills.reduce((a, f) => a + f.quantity, 0);
      const ps = x.fills.map((f) => f.price);
      if (x.fills.some((f) => f.time < x.time || f.time >= x.time + 60_000 && x.time !== bars.at(-1) || f.side !== (x.shape === 'arrowUp' ? 'buy' : 'sell'))) ok = false;
      if (x.price < Math.min(...ps) - 1e-9 || x.price > Math.max(...ps) + 1e-9) ok = false;
      if (!near(x.fills.reduce((a, f) => a + f.price * f.quantity, 0) / q, x.price, 1e-9)) ok = false;
    }
    if (ms.some((x, i) => i > 0 && x.time < ms[i - 1].time)) ok = false;
    if (!ok && bads++ < 3) console.log(json(fs));
  }
  check('markers properties (300 random)', bads === 0, `${bads} bad`);
}

// Line triggers, on a stand-in for the chart's public API.
function fakeChart(times, { mode = 'normal' } = {}) {
  const handlers = {};
  const drawings = new Map();
  let next = 1;
  const chart = {
    indexOfTime: (t) => { const i = times.indexOf(t); return i < 0 ? null : i; },
    dataRange: () => (times.length ? { from: 0, to: times.length - 1 } : null),
    timeAtIndex: (i) => (Number.isInteger(i) && i >= 0 && i < times.length ? times[i] : null),
    priceScale: () => ({ mode }),
    on: (n, f) => { (handlers[n] ??= new Set()).add(f); },
    off: (n, f) => handlers[n]?.delete(f),
    emit: (n, e) => handlers[n]?.forEach((f) => f(e)),
    listeners: () => Object.values(handlers).reduce((a, h) => a + h.size, 0),
    drawings: {
      get: (id) => drawings.get(id) ?? null,
      paneOf: () => 0,
      add: (g) => { drawings.set(next, g); return next++; },
      move: (id, anchors) => { drawings.set(id, { ...drawings.get(id), anchors }); chart.emit('drawingModified', { id }); },
      remove: (id) => { drawings.delete(id); chart.emit('drawingRemoved', { id }); },
    },
  };
  return chart;
}
{
  // The core's own test vector (drawing/mod.rs): times 100, 200, 400.
  const c = fakeChart([100, 200, 400]);
  const got = [200, 300, 800, 0, 100, 400, 250].map((t) => logicalIndexOf(c, t));
  check('logical index like the core', json(got) === '[1,1.5,4,-1,0,2,1.25]', json(got));
  check('logical index of one bar and none', logicalIndexOf(fakeChart([1000]), 61_000) === 1 && logicalIndexOf(fakeChart([]), 5) === null
    && logicalIndexOf(c, NaN) === null && logicalIndexOf(c, new Date(300)) === 1.5);

  const times = Array.from({ length: 10 }, (_, i) => i * 60_000);
  const ch = fakeChart(times);
  // From 100 at bar 2 to 110 at bar 4: 105 at bar 3, 115 at bar 5 for a ray.
  const anchors = [{ time: 120_000, price: 100 }, { time: 240_000, price: 110 }];
  const kinds = {};
  for (const kind of ['trend_line', 'ray', 'extended_line', 'horizontal_line', 'horizontal_ray']) {
    const t = createLineTrigger(ch, ch.drawings.add({ kind, anchors }), { onTrigger() {} });
    kinds[kind] = [60_000, 180_000, 300_000].map((x) => t.lineAt(x));
    t.destroy();
  }
  check('line values by kind', json(kinds) === json({
    trend_line: [null, 105, null], ray: [null, 105, 115], extended_line: [95, 105, 115],
    horizontal_line: [100, 100, 100], horizontal_ray: [null, 100, 100],
  }), json(kinds));
  // Beyond the data (last bar 540 000) the spacing of the last two bars.
  const ext = createLineTrigger(ch, ch.drawings.add({ kind: 'extended_line', anchors }), { onTrigger() {} });
  check('line beyond the data', near(ext.lineAt(660_000), 100 + 9 * 5), ext.lineAt(660_000));
  const log = fakeChart(times, { mode: 'logarithmic' });
  const lt = createLineTrigger(log, log.drawings.add({ kind: 'trend_line', anchors: [{ time: 0, price: 10 }, { time: 120_000, price: 1000 }] }), { onTrigger() {} });
  check('log scale interpolates in log', near(lt.lineAt(60_000), 100));

  const fired = [];
  const id = ch.drawings.add({ kind: 'horizontal_line', anchors: [{ time: 0, price: 100 }] });
  const up = createLineTrigger(ch, id, { mode: 'crossUp', once: false, onTrigger: (e) => fired.push(e) });
  const seq = [101, 99, 100, 102, 98, 101].map((p) => up.update(60_000, p));
  check('crossUp', json(seq) === '[false,false,true,false,false,true]' && fired[0].line === 100 && fired[0].price === 100 && fired[0].drawing === id, json(seq));
  const down = createLineTrigger(ch, id, { mode: 'crossDown', onTrigger() {} });
  const dseq = [99, 101, 100.5, 99, 102, 98].map((p) => down.update(0, p));
  check('crossDown once', json(dseq) === '[false,false,false,true,false,false]' && !down.active, json(dseq));
  const touch = createLineTrigger(ch, id, { once: false, onTrigger() {} });
  const tseq = [100, 101, 100, 100, 99, 101].map((p) => touch.update(0, p));
  check('touch', json(tseq) === '[false,false,true,false,false,true]', json(tseq));
  const close = createLineTrigger(ch, id, { mode: 'close', once: false, onTrigger() {} });
  const cseq = [[99, true], [101, false], [99.5, true], [101, true], [100, true], [99, true]].map(([p, c]) => close.update(0, p, c));
  check('close', json(cseq) === '[false,false,false,true,false,true]', json(cseq));
  check('bad prices ignored', !touch.update(0, NaN) && !touch.update(0, '101'));

  // Moving the line takes a new base: dragging it over the price does not fire.
  const mv = ch.drawings.add({ kind: 'horizontal_line', anchors: [{ time: 0, price: 100 }] });
  const mt = createLineTrigger(ch, mv, { onTrigger() {} });
  mt.update(0, 99);
  ch.drawings.move(mv, [{ time: 0, price: 98 }]);
  check('a moved line does not fire', mt.update(0, 99) === false && mt.update(0, 97.5) === true);
  // Leaving the segment drops the base.
  const seg = ch.drawings.add({ kind: 'trend_line', anchors });
  const st = createLineTrigger(ch, seg, { onTrigger() {} });
  check('outside the segment', !st.update(180_000, 104) && !st.update(400_000, 200) && !st.update(180_000, 106) && st.update(180_000, 104));
  ch.drawings.remove(seg);
  check('removed drawing: inactive', !st.active && !st.update(180_000, 106) && st.lineAt(180_000) === null);
  const before = ch.listeners();
  const tmp = createLineTrigger(ch, id, { onTrigger() {} });
  tmp.destroy();
  tmp.destroy();
  check('destroy removes the listeners', ch.listeners() === before);
  const box = ch.drawings.add({ kind: 'rectangle', anchors });
  const badT = [() => createLineTrigger(ch, 999, { onTrigger() {} }), () => createLineTrigger(ch, box, { onTrigger() {} }),
    () => createLineTrigger(ch, id, { mode: 'cross', onTrigger() {} }), () => createLineTrigger(ch, id, {})];
  check('trigger rejects bad options', badT.every(throws));

  // Properties: never on the first update, and a fired update is on the right side.
  const r = rng(4);
  let bads = 0;
  for (let n = 0; n < 300; n++) {
    const m = ['touch', 'crossUp', 'crossDown'][Math.floor(r() * 3)];
    const level = 90 + r() * 20;
    const hid = ch.drawings.add({ kind: 'horizontal_line', anchors: [{ time: 0, price: level }] });
    const t = createLineTrigger(ch, hid, { mode: m, once: false, onTrigger() {} });
    let p = 100;
    let ok = true;
    let prev = null;
    for (let k = 0; k < 200; k++) {
      p += (r() - 0.5) * 3;
      const f = t.update(0, p);
      if (f && (k === 0 || (m === 'crossUp' && (p < level || prev >= level)) || (m === 'crossDown' && (p > level || prev <= level))
        || (m === 'touch' && (prev - level) * (p - level) > 0))) ok = false;
      prev = p;
    }
    t.destroy();
    if (!ok && bads++ < 3) console.log(m, level);
  }
  check('trigger properties (300 random walks)', bads === 0, `${bads} bad`);
}

// riskQuantity still holds.
check('riskQuantity', riskQuantity({ entry: 100, stop: 95, risk: 100 }) === 20);

console.log(`${failed ? 'FAIL' : 'PASS'} trading unit: ${passed}/${passed + failed} checks`);
process.exit(failed ? 1 : 0);
