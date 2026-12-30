// Reads with the package of an instant voice, inside a real browser: node instant.mjs <folder>
import http from 'node:http'; import fs from 'node:fs'; import path from 'node:path'; import { chromium } from 'playwright';
const root = path.resolve(process.argv[2]), types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json' };
const server = http.createServer((q, r) => { const f = path.join(root, decodeURIComponent(q.url.split('?')[0].replace(/\/$/, '/index.html'))); if (!f.startsWith(root) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { 'Content-Type': types[path.extname(f)] || 'application/octet-stream' }); fs.createReadStream(f).pipe(r) }).listen(0, '127.0.0.1');
await new Promise(f => server.on('listening', f));
const browser = await chromium.launch(), page = await browser.newPage(); let bad = 0; page.on('pageerror', e => { console.log(String(e)); bad++ });
await page.goto(`http://127.0.0.1:${server.address().port}/`); await page.waitForSelector('#say:not([disabled])', { timeout: 60000 });
const r = await page.evaluate(async () => { const { loadVoice } = await import('./voxarium-voice.js'), v = await loadVoice(), t = performance.now(), s = await v.make('Hai tre nuovi messaggi e una chiamata persa alle 9:30.'); return { ms: Math.round(performance.now() - t), seconds: s.samples.length / s.rate, loud: Math.max(...s.samples.map(Math.abs)) } });
console.log(r); await page.click('#say'); await page.waitForFunction(() => document.getElementById('now').textContent.startsWith('Ciao'), null, { timeout: 30000 });
await browser.close(); server.close(); if (bad || r.seconds < 1 || !(r.loud > 0)) process.exit(1);
