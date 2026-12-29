/* Two ways to see a recording. The trace is a drawing of the performance; the spectrum shows which frequencies sound, moment by moment. */
let audioView = 'trace';
try { if (localStorage.getItem('audioView') === 'spectrum') audioView = 'spectrum' } catch { /* the trace it is */ }
const SPECTRUM = { rate: 22050, size: 1024, columns: 480, rows: 112, low: 80, high: 8000 };
const spectra = new Map(); // address -> promise of the levels, 0 to 1

const spectrumQueue = { running: 0, waiting: [] };
async function fewAtATime(job) {
  if (spectrumQueue.running >= 2) await new Promise(go => spectrumQueue.waiting.push(go));
  spectrumQueue.running++;
  try { return await job() } finally { spectrumQueue.running--; spectrumQueue.waiting.shift()?.() }
}

function fft(re, im) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) { let b = n >> 1; for (; j & b; b >>= 1) j ^= b; j ^= b; if (i < j) { [re[i], re[j]] = [re[j], re[i]] } }
  for (let len = 2; len <= n; len <<= 1) {
    const step = -2 * Math.PI / len, half = len >> 1;
    for (let k = 0; k < half; k++) {
      const c = Math.cos(step * k), s = Math.sin(step * k);
      for (let i = k; i < n; i += len) { const j = i + half, x = re[j] * c - im[j] * s, y = re[j] * s + im[j] * c; re[j] = re[i] - x; im[j] = im[i] - y; re[i] += x; im[i] += y }
    }
  }
}

/* Rows go from low to high notes in equal musical steps, as the ear hears them. Levels are relative to the loudest point. */
function spectrumOf(x) {
  const { rate, size, columns, rows, low, high } = SPECTRUM, out = new Float32Array(columns * rows), hann = Float32Array.from({ length: size }, (_, i) => .5 - .5 * Math.cos(2 * Math.PI * i / size));
  const bins = Float32Array.from({ length: rows + 1 }, (_, r) => low * (high / low) ** (r / rows) * size / rate), power = new Float32Array(size / 2 + 1);
  let top = 1e-12;
  for (let c = 0; c < columns; c++) {
    const from = Math.round((c + .5) * x.length / columns - size / 2), re = new Float32Array(size), im = new Float32Array(size);
    for (let i = 0; i < size; i++) { const k = from + i; if (k > 0 && k < x.length) re[i] = (x[k] - .9 * x[k - 1]) * hann[i] }
    fft(re, im);
    for (let i = 0; i <= size / 2; i++) power[i] = re[i] * re[i] + im[i] * im[i];
    for (let r = 0; r < rows; r++) {
      const a = bins[r], b = bins[r + 1]; let p = 0;
      if (b - a < 1) { const m = (a + b) / 2, i = Math.floor(m), f = m - i; p = power[i] * (1 - f) + power[i + 1] * f } else for (let i = Math.floor(a); i < b; i++) p = Math.max(p, power[i]);
      out[c * rows + r] = p; if (p > top) top = p;
    }
  }
  for (let i = 0; i < out.length; i++) out[i] = Math.max(0, 1 + 10 * Math.log10(out[i] / top + 1e-12) / 62);
  return out;
}

function spectrum(url) {
  if (!spectra.has(url)) {
    if (spectra.size > 80) spectra.delete(spectra.keys().next().value);
    const p = fewAtATime(async () => {
      const r = await fetch(url); if (!r.ok) throw Error(r.status);
      const audio = await new OfflineAudioContext(1, 1, SPECTRUM.rate).decodeAudioData(await r.arrayBuffer());
      return { levels: spectrumOf(audio.getChannelData(0)), seconds: audio.duration };
    });
    p.catch(() => spectra.delete(url)); spectra.set(url, p);
  }
  return spectra.get(url);
}

/* From the paper, through gold, to the ink of the voice: the stronger the sound, the darker the mark. */
function paintSpectrum(canvas, levels, ink) {
  const { columns, rows } = SPECTRUM, c = canvas.getContext('2d'), img = c.createImageData(columns, rows), gold = [214, 158, 62];
  for (let x = 0; x < columns; x++) for (let r = 0; r < rows; r++) {
    const v = levels[x * rows + r], i = ((rows - 1 - r) * columns + x) * 4, t = Math.max(0, Math.min(1, (v - .45) / .4));
    for (let k = 0; k < 3; k++) img.data[i + k] = gold[k] + (ink[k] - gold[k]) * t;
    img.data[i + 3] = 255 * Math.max(0, Math.min(1, (v - .12) / .5)) ** 1.2;
  }
  c.putImageData(img, 0, 0);
}
const inkOf = node => { const c = document.createElement('canvas').getContext('2d'); c.fillStyle = getComputedStyle(node).color; c.fillRect(0, 0, 1, 1); return c.getImageData(0, 0, 1, 1).data };

const seen = new IntersectionObserver(all => all.forEach(e => { if (e.isIntersecting) { seen.unobserve(e.target); e.target.drawView(true) } }), { rootMargin: '200px' });

/* Gives a trace the second view. The address can change while the voice is being shaped. */
function withSpectrum(b, address) {
  let shown = '';
  const sheets = [0, 1].map(i => el('canvas', { width: SPECTRUM.columns, height: SPECTRUM.rows, class: i ? 'played' : 'whole' })), point = b.punto;
  const box = el('span', { class: 'spectrum', 'aria-hidden': 'true' }, sheets, el('i', { style: 'bottom:87%' }, '5 kHz'), el('i', { style: 'bottom:52%' }, '1 kHz'), el('i', { style: 'bottom:17%' }, '200 Hz'));
  b.append(box);
  b.punto = q => { point(q); sheets[1].style.clipPath = `inset(0 ${100 - Math.max(0, Math.min(1, q)) * 100}% 0 0)` };
  b.drawView = async visible => {
    if (audioView !== 'spectrum') { b.classList.remove('as-spectrum'); return }
    if (!visible && !b.classList.contains('as-spectrum')) { seen.observe(b); return }
    const url = typeof address === 'function' ? address() : address;
    if (url === shown) { b.classList.add('as-spectrum'); return }
    shown = url;
    try { const s = await spectrum(url); if (shown !== url) return; const ink = inkOf(b); sheets.forEach(c => paintSpectrum(c, s.levels, ink)); if (audioView === 'spectrum') b.classList.add('as-spectrum') }
    catch { shown = ''; b.classList.remove('as-spectrum') }
  };
  b.drawView(false);
}

function viewSwitch() {
  const say = el('p', { class: 'aiuto' }), box = el('div', { class: 'view-switch' }), draw = () => {
    document.body.classList.toggle('spectra', audioView === 'spectrum');
    say.textContent = audioView === 'spectrum' ? _('In basso le note gravi, in alto quelle acute. Più il segno è scuro, più il suono è forte.', 'Low notes at the bottom, high notes at the top. The darker the mark, the louder the sound.')
      : _('La linea sale quando la voce sale di tono. Più è spessa, più la voce è forte.', 'The line rises when the voice rises in pitch. The thicker it is, the louder the voice.');
    box.replaceChildren(segments([['trace', _('Traccia', 'Trace')], ['spectrum', _('Spettro', 'Spectrum')]], audioView, v => { audioView = v; ricorda.set('audioView', v); draw(); document.querySelectorAll('.tratto').forEach(b => b.drawView?.(false)) }, _('Come mostrare l’audio', 'How to show the audio')), say);
  };
  draw(); return box;
}
