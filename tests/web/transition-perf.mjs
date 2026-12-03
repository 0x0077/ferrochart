// Frame times during transitions on a throttled phone: runs
// tests/web/pages/transition-perf.html in Chromium emulating
// a Pixel 7 with the CPU slowed down 4×, through 7 period switches, a type
// switch each way and two symbol fades.
//
//   scripts/build-npm.sh
//   cd tests/web && node transition-perf.mjs [auto|webgl2 ...]
//
// Measured: the intervals between animation frames while a transition runs
// (budget: p95 ≤ 16.7 ms plus 1 ms of vsync jitter) and the time each switch
// blocks the page (beginTransition + setData, reported only).
import { chromium, devices } from 'playwright';
import { serve } from './serve.mjs';

const BUDGET_MS = 16.7;
const JITTER_MS = 1.0;
const THROTTLE = 4;

const pct = (sorted, q) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
const fmt = (v) => v.toFixed(1);

async function run(renderer, port) {
  const browser = await chromium.launch({ headless: false });
  try {
    const context = await browser.newContext({ ...devices['Pixel 7'] });
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
    await page.goto(`http://127.0.0.1:${port}/tests/web/pages/transition-perf.html?renderer=${renderer}`);
    await page.waitForFunction(() => window.__ready, null, { timeout: 60_000 });
    const cdp = await context.newCDPSession(page);
    await cdp.send('Emulation.setCPUThrottlingRate', { rate: THROTTLE });
    const { intervals, starts } = await page.evaluate(() => window.__run());
    const s = [...intervals].sort((a, b) => a - b);
    const p95 = pct(s, 0.95);
    const long = s.filter((v) => v > BUDGET_MS * 1.5).length;
    const ok = errors.length === 0 && s.length > 50 && p95 <= BUDGET_MS + JITTER_MS;
    console.log(
      `${ok ? 'PASS' : 'FAIL'} chromium/Pixel 7 ×${THROTTLE} CPU/${renderer}: ` +
      `${s.length} frames, p50 ${fmt(pct(s, 0.5))} ms, p95 ${fmt(p95)} ms, max ${fmt(s.at(-1))} ms, ` +
      `${long} over ${fmt(BUDGET_MS * 1.5)} ms; switch blocks the page ` +
      `p50 ${fmt(pct([...starts].sort((a, b) => a - b), 0.5))} ms, max ${fmt(Math.max(...starts))} ms`,
    );
    for (const e of errors) console.log(`  error: ${e}`);
    return ok;
  } finally {
    await browser.close();
  }
}

const renderers = process.argv.slice(2).length ? process.argv.slice(2) : ['auto', 'webgl2'];
const server = await serve();
const { port } = server.address();
let ok = true;
try {
  for (const r of renderers) ok = (await run(r, port)) && ok;
} finally {
  server.close();
}
process.exit(ok ? 0 : 1);
