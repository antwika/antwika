// Measures the web app's frames in a headless browser: fast-forwards the
// colony served at URL to tick TARGET, printing as it goes, then counts
// frames at the normal pace for SECS seconds (D-462).
// Usage: cargo xtask web --release; cargo xtask serve --port 8097 &
//        node web-frames.js http://localhost:8097/ TARGET [SECS=12]
// Env: TAPS, how many speed steps up to fast-forward by (2 is four times
// the pace, which a grown colony keeps up with; more and the page falls
// behind and the measure is of that); LIMIT, the most milliseconds to
// fast-forward for; CHROME, the browser, if not Playwright's cached
// headless shell. Run it on a quiet machine: a busy one's frames are long
// of themselves.
const { spawn } = require('child_process');
const [url, target, secs] = [process.argv[2], Number(process.argv[3]), Number(process.argv[4] || 12)];
const bin = process.env.CHROME || process.env.HOME + '/.cache/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-linux64/chrome-headless-shell';
const chrome = spawn(bin, ['--remote-debugging-port=9333', '--no-sandbox', '--window-size=1280,720', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', 'about:blank'], { stdio: 'ignore' });
const sleep = ms => new Promise(r => setTimeout(r, ms));
(async () => {
  let page;
  for (let i = 0; i < 50 && !page; i++) { await sleep(200); try { page = (await (await fetch('http://127.0.0.1:9333/json')).json()).find(t => t.type === 'page'); } catch (e) {} }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise(r => ws.addEventListener('open', r));
  let id = 0; const waiting = new Map();
  ws.addEventListener('message', m => { const msg = JSON.parse(m.data); if (msg.id && waiting.has(msg.id)) { waiting.get(msg.id)(msg); waiting.delete(msg.id); } });
  const send = (method, params = {}) => new Promise(r => { const n = ++id; waiting.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
  const run = async expression => (await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result?.result?.value;
  await send('Runtime.enable'); await send('Page.enable');
  await send('Page.navigate', { url });
  await sleep(8000);
  await run(`(async () => { window.app = await import('./antwika_web.js'); window.tap = async key => { app.press(key, true); await new Promise(r => setTimeout(r, 80)); app.press(key, false); await new Promise(r => setTimeout(r, 80)); }; })()`);
  const title = () => run('"tick " + app.tick()');
  const tick = async () => Number(((await title()) || '').match(/tick (\d+)/)?.[1] || 0);
  console.log('start', await title());
  const taps = Number(process.env.TAPS || 2);
  for (let i = 0; i < taps; i++) await run(`tap(']')`);
  const began = Date.now(); let last = 0;
  while ((last = await tick()) < target && Date.now() - began < Number(process.env.LIMIT || 1500000)) { console.log(Math.round((Date.now() - began) / 1000) + 's', await title()); await sleep(15000); }
  for (let i = 0; i < taps; i++) await run(`tap('[')`);
  await sleep(2000);
  console.log('at', await title());
  const frames = await run(`new Promise(resolve => { const secs = ${secs}; const deltas = []; let last = performance.now(); const start = last; function frame(t) { deltas.push(t - last); last = t; if (t - start < secs * 1000) requestAnimationFrame(frame); else { const d = deltas.slice(1).sort((a, b) => a - b); const q = p => +d[Math.min(d.length - 1, Math.floor(d.length * p))].toFixed(1); const mean = d.reduce((a, b) => a + b, 0) / d.length; resolve(JSON.stringify({ frames: d.length, fps: +(1000 / mean).toFixed(1), p50: q(0.5), p90: q(0.9), p99: q(0.99), max: q(1), over20: d.filter(x => x > 20).length, over33: d.filter(x => x > 33).length, over50: d.filter(x => x > 50).length })); } } requestAnimationFrame(frame); })`);
  console.log(frames);
  console.log('end', await title());
  ws.close(); chrome.kill(); process.exit(0);
})();
