/* The script as a text file: people, Voxarium and AI assistants read the same format. The rules travel with it, in lines that start with #. */
const LINE = { pausa: .45, velocita: 1, altezza: 0, volume: 0, lingua: '' };
const SETTINGS = { pausa: 'pausa', pause: 'pausa', velocita: 'velocita', 'velocità': 'velocita', speed: 'velocita', altezza: 'altezza', pitch: 'altezza', volume: 'volume', lingua: 'lingua', language: 'lingua' };
const settingName = k => EN ? { pausa: 'pause', velocita: 'speed', altezza: 'pitch', volume: 'volume', lingua: 'language' }[k] : k;

function writeScript(p, title) {
  const cast = castOf(p), others = T.voci.map(v => v.nome).filter(n => !cast.includes(n)), tones = Object.keys(T.toni);
  const a = bello(cast[0] || T.voci[0]?.nome || 'Anna'), b = bello(cast[1] || cast[0] || T.voci[1]?.nome || a), has = t => tones.includes(t) ? nomeTono(t).toLowerCase() : nomeTono(tones[0]).toLowerCase();
  const about = n => { const v = voiceOf(n); return `#   - ${bello(n)}: ${chiE(v.personaggio)}, ${nomeLingua(v.lingua, true)}${v.descrizione ? `. ${v.descrizione.replace(/\s+/g, ' ')}` : ''}` };
  const rules = _(`COPIONE DI VOXARIUM
Le righe che iniziano con # sono istruzioni: Voxarium le salta.

PER UN ASSISTENTE IA
Scrivi o modifica il copione qui sotto seguendo queste regole.
Rispondi con il file completo, in testo semplice, senza commenti prima o dopo.

COME SI SCRIVE UNA BATTUTA
Una battuta per riga:  Nome (tono) [indicazioni] {regolazioni}: testo
Solo il nome e il testo sono obbligatori. Esempi:
  ${a}: Buongiorno a tutti.
  ${b} (${has('arrabbiato')}): Chi ha bussato alla porta?
  ${a} (${has('triste')}) [tired, almost in tears] {pausa 1.5}: Non lo so più.

REGOLE
1. Usa solo i nomi delle voci elencate sotto, scritti nello stesso modo.
2. Usa solo i toni elencati sotto. Senza tono la voce resta neutra.
3. Le indicazioni dicono come recitare. Scrivile in inglese, brevi, separate da virgole.
4. Dopo i due punti va solo quello che si deve sentire: niente didascalie, rumori, emoji o grassetti.
5. Tieni le battute brevi, una o due frasi. Dividi un discorso lungo in più battute.
6. Scrivi numeri, sigle e simboli come si leggono: «venti euro», non «20 €».
7. Le regolazioni si possono omettere: {pausa 1.5} secondi di silenzio dopo la battuta, da 0 a 5; {velocità 1.1} da 0.6 a 1.6;
   {altezza -1} da -5 a 5; {volume 2} da -12 a 6; {lingua en} se la battuta è in un'altra lingua. Più di una: {pausa 1, velocità 0.9}.`,
`VOXARIUM SCRIPT
Lines that start with # are instructions: Voxarium skips them.

FOR AN AI ASSISTANT
Write or edit the script below following these rules.
Reply with the complete file, in plain text, with no comments before or after it.

HOW TO WRITE A LINE
One line per row:  Name (tone) [directions] {settings}: text
Only the name and the text are required. Examples:
  ${a}: Good morning everyone.
  ${b} (${has('arrabbiato')}): Who knocked at the door?
  ${a} (${has('triste')}) [tired, almost in tears] {pause 1.5}: I don't know any more.

RULES
1. Use only the names of the voices listed below, written the same way.
2. Use only the tones listed below. Without a tone the voice stays neutral.
3. Directions say how to act. Write them in English, short, separated by commas.
4. After the colon goes only what must be heard: no stage directions, noises, emoji or bold.
5. Keep lines short, one or two sentences. Split a long speech into several lines.
6. Write numbers, abbreviations and symbols as they are read: “twenty euros”, not “€20”.
7. Settings can be left out: {pause 1.5} seconds of silence after the line, from 0 to 5; {speed 1.1} from 0.6 to 1.6;
   {pitch -1} from -5 to 5; {volume 2} from -12 to 6; {language it} if the line is in another language. More than one: {pause 1, speed 0.9}.`);
  const head = [...rules.split('\n').map(x => x ? '# ' + x : '#'), '#', '# ' + _('VOCI DI QUESTO PROGETTO', 'VOICES OF THIS PROJECT'), ...(cast.length ? cast : others).map(about),
    ...(cast.length && others.length ? ['#', '# ' + _('ALTRE VOCI DISPONIBILI, solo se servono altri personaggi', 'OTHER VOICES AVAILABLE, only if more characters are needed'), ...others.map(about)] : []),
    '#', '# ' + _('TONI', 'TONES'), '#   ' + tones.map(t => nomeTono(t).toLowerCase()).join(', ')];
  const one = x => String(x || '').replace(/\s+/g, ' ').trim();
  const line = r => { const s = Object.entries(LINE).filter(([k, d]) => (r[k] ?? d) !== d).map(([k]) => `${settingName(k)} ${r[k]}`).join(', '), d = one(r.indicazione).replace(/[[\]]/g, '');
    return bello(r.voce) + (r.tono && r.tono !== 'neutro' ? ` (${nomeTono(r.tono).toLowerCase()})` : '') + (d ? ` [${d}]` : '') + (s ? ` {${s}}` : '') + ': ' + one(r.testo) };
  return [...head, '', `${_('Titolo', 'Title')}: ${one(title)}`, `${_('Descrizione', 'Description')}: ${one(p.description)}`, '', ...p.righe.filter(r => r.testo.trim()).map(line), ''].join('\n');
}

/* Forgiving on purpose: a list pasted from anywhere works too. Names are optional, and `voices` says who an unknown name is. */
function readScript(text, first, voices = {}) {
  const norm = x => x.normalize('NFC').replaceAll('_', ' ').replace(/\s+/g, ' ').trim().toLowerCase(), tones = Object.keys(T.toni), unknown = new Map(), about = {}, lines = [];
  const tone = x => tones.find(k => [k, nomeTono(k), TONI_EN[k] || k].some(y => norm(y) === norm(x)));
  let who = first;
  for (const raw of text.replace(/^\uFEFF/, '').split(/\r?\n/)) {
    const t = raw.trim().replaceAll('**', ''); if (!t || t.startsWith('#') || t.startsWith('```')) continue;
    const h = !lines.length && t.match(/^(titolo|title|descrizione|description)\s*:\s*(.*)$/i);
    if (h && !T.voci.some(v => norm(v.nome) === norm(h[1]))) { about[/^t/i.test(h[1]) ? 'title' : 'description'] = h[2].trim(); continue }
    const m = t.match(/^(?:[-•]\s+)?([^:()[\]{}]{1,60}?)\s*((?:\([^)]*\)\s*|\[[^\]]*\]\s*|\{[^}]*\}\s*)*):\s+(.+)$/), known = m && T.voci.find(v => norm(v.nome) === norm(m[1])), name = m && m[1].trim();
    /* Without a voice of that name it could be a sentence with a colon: only something short, or with a tone, is taken for a name. */
    const looks = m && !known && (m[2] || name.split(/\s+/).length <= 3), v = known?.nome || looks && voices[norm(name)];
    if (looks) unknown.set(norm(name), { name, lines: (unknown.get(norm(name))?.lines || 0) + 1 });
    if (!v) { lines.push(newLine(who, { testo: t })); continue }
    who = v; const over = { testo: m[3].trim() }, hints = [];
    for (const [, round, square, curly] of m[2].matchAll(/\(([^)]*)\)|\[([^\]]*)\]|\{([^}]*)\}/g)) {
      if (round != null) { const k = tone(round); k ? over.tono = k : round.trim() && hints.push(round.trim()) }
      else if (square != null) square.trim() && hints.push(square.trim());
      else for (const [, k, x] of curly.matchAll(/([\p{L}]+)\s*[:=]?\s*(-?\d+(?:[.,]\d+)?|[a-z]{2,3})/giu)) { const f = SETTINGS[k.toLowerCase()]; if (f === 'lingua') { if (T.lingue.includes(x.toLowerCase())) over.lingua = x.toLowerCase() } else if (f && !isNaN(parseFloat(x))) { const lim = FINI().find(y => y.k === f); over[f] = Math.max(lim.min, Math.min(lim.max, parseFloat(x.replace(',', '.')))) } }
    }
    if (hints.length) over.indicazione = hints.join(', ').slice(0, 200);
    lines.push(newLine(who, over));
  }
  return { lines, unknown, ...about };
}

/* A line that did not change keeps its recordings. */
function keepTakes(lines, old) {
  const left = [...old];
  return lines.map(l => { const same = x => x.voce === l.voce && x.testo.replace(/\s+/g, ' ').trim() === l.testo; let i = left.findIndex(x => same(x) && x.tono === l.tono && (x.indicazione || '') === l.indicazione); if (i < 0) i = left.findIndex(same); if (i < 0) return l; const [x] = left.splice(i, 1); return { ...l, id: x.id, takes: x.takes, scelto: x.scelto, manuale: x.manuale, detto: x.detto } });
}

function importScript() {
  const first = castOf(P)[0] || T.voci[0].nome, voices = {}; let replace = P.righe.length > 0, read = null, names = '';
  const file = el('input', { type: 'file', accept: '.txt,.md,text/plain,text/markdown', hidden: true }), area = el('textarea', { rows: 9, 'aria-label': _('Copione', 'Script'), placeholder: EN ? `${bello(first)}: Good morning everyone.\n${bello(first)} (angry): Who knocked at the door?` : `${bello(first)}: Buongiorno a tutti.\n${bello(first)} (arrabbiato): Chi ha bussato alla porta?`, oninput: () => look() });
  const load = prova(async f => { if (!f) return; if (f.size > 1e6) throw Error(_('Questo file è troppo grande per essere un copione.', 'This file is too big to be a script.')); area.value = await f.text(); look() });
  file.onchange = () => load(file.files[0]); area.ondragover = e => e.preventDefault(); area.ondrop = e => { if (e.dataTransfer.files[0]) { e.preventDefault(); load(e.dataTransfer.files[0]) } };
  const found = el('p', { role: 'status', class: 'aiuto' }), who = el('div', { class: 'unknown' }), effect = el('p', { class: 'aiuto' });
  const result = () => replace ? keepTakes(read.lines, P.righe) : [...P.righe, ...read.lines];
  const look = () => {
    read = readScript(area.value, first, voices); const n = {}; read.lines.forEach(l => n[l.voce] = (n[l.voce] || 0) + 1);
    found.textContent = read.lines.length ? (read.title ? `«${read.title}». ` : '') + linesText(read.lines.length) + ': ' + Object.entries(n).map(([k, x]) => `${bello(k)} ${x}`).join(', ') + '.' : area.value.trim() ? _('Qui non c’è ancora nessuna battuta.', 'There are no lines here yet.') : '';
    const key = [...read.unknown.keys()].join('|');
    if (key !== names) { names = key; metti(who, ...(read.unknown.size ? [el('p', {}, el('b', {}, _('Queste voci non ci sono. Chi le recita?', 'These voices don’t exist. Who acts them?'))), ...[...read.unknown].map(([k, u]) => { const s = scelta([['', _('Nessuno: è solo testo', 'Nobody: it is just text')], ...T.voci.map(v => [v.nome, bello(v.nome)])], voices[k] || '', { class: 'breve', onchange: () => { voices[k] = s.value; look() } }); return el('label', { class: 'fila' }, el('span', { style: 'flex:1' }, `${u.name} (${linesText(u.lines)})`), s) })] : [])) }
    const lost = replace && read.lines.length ? P.righe.filter(r => r.takes.length && !result().some(x => x.id === r.id)).length : 0, kept = replace && read.lines.length ? result().filter(r => r.takes.length).length : 0;
    effect.textContent = !read.lines.length || !replace ? '' : [kept ? _(`Battute già registrate che restano: ${kept}.`, `Recorded lines that stay: ${kept}.`) : '', lost ? _(`Battute registrate che escono dal progetto: ${lost}.`, `Recorded lines that leave the project: ${lost}.`) : ''].filter(Boolean).join(' ');
  };
  dialogo(_('Importa un copione', 'Import a script'), [el('p', {}, _('Scegli un file, trascinalo qui o incolla il testo. Una battuta per riga, con il nome prima dei due punti e il tono tra parentesi.', 'Choose a file, drop it here or paste the text. One line per row, with the name before the colon and the tone in brackets.')),
    el('div', {}, el('button', { type: 'button', class: 'bordo', onclick: () => file.click() }, _('Scegli un file', 'Choose a file')), file), area, found, who,
    P.righe.length ? segments([[true, _('Sostituisci il copione', 'Replace the script')], [false, _('Aggiungi in fondo', 'Add at the end')]], replace, x => { replace = x; look() }, _('Che cosa fare', 'What to do')) : null, effect].filter(Boolean),
    _('Importa', 'Import'), async () => {
      look(); if (!read.lines.length) throw Error(_('Non c’è ancora nessuna battuta: scegli un file o incolla il testo.', 'There are no lines yet: choose a file or paste the text.'));
      const was = P.righe.length; P.righe = result(); if (replace || !was) { if (read.title) P.title = read.title.slice(0, 80); if (read.description != null) P.description = read.description.slice(0, 500) }
      P.cast = castOf(P); draft = editing = null; salva(); disegna();
    });
  look();
}

function exportScript() {
  const text = writeScript(P, titleOf()), copy = el('button', { type: 'button', class: 'bordo', onclick: prova(async () => { try { await navigator.clipboard.writeText(text) } catch { const t = el('textarea', { value: text, style: 'position:fixed;opacity:0' }); $('#finestra').append(t); t.select(); const ok = document.execCommand('copy'); t.remove(); if (!ok) throw Error(_('Non riesco a copiare: scarica il file.', 'I can’t copy it: download the file.')) } copy.textContent = _('Copiato', 'Copied') }) }, _('Copia tutto', 'Copy everything'));
  dialogo(_('Esporta il copione', 'Export the script'), [
    el('p', {}, _('È un file di testo. In alto ci sono le regole del formato, le tue voci e i toni: basta darlo a un assistente IA insieme alla tua idea, e poi importare la risposta.', 'It is a text file. At the top it has the rules of the format, your voices and the tones: give it to an AI assistant with your idea, then import the answer.')),
    el('pre', { class: 'codice scriptfile', tabIndex: 0 }, text), el('div', { class: 'fila' }, copy, el('span', { class: 'aiuto' }, _('Contiene solo testo: le registrazioni si scaricano con «Scarica l’audio».', 'It holds only text: recordings are downloaded with “Download audio”.')))],
    _('Scarica il file', 'Download the file'), async () => { const a = el('a', { href: URL.createObjectURL(new Blob(['\uFEFF' + text], { type: 'text/plain;charset=utf-8' })), download: `${titleOf().replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim() || 'voxarium'} - ${_('copione', 'script')}.txt` }); a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 9000) });
}
