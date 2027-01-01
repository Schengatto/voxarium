/* The instant version of a voice: made once, then it reads any text at once, here and inside other apps. */
let engineLines = 1000, engineCard, instant = null, instantText = '', enginePace = [];
const ENGINE_SIZES = () => [[500, _('Veloce', 'Quick'), _('500 frasi', '500 sentences')], [1000, _('Consigliata', 'Suggested'), _('1000 frasi', '1000 sentences')], [1500, _('Migliore', 'Best'), _('1500 frasi', '1500 sentences')]];
/* How long it takes on this computer, in seconds, from the fastest to the slowest guess. What was measured here counts as it is, with a small margin; the rest is a wide guess. */
function engineTime(lines) {
  const { pace = {}, card, ear } = engineCard || {}, m = card?.memory || 0, steps = Math.min(18000, Math.max(3000, lines * 12)), near = v => [v * .85, v * 1.25];
  const voice = pace.voice ? near(pace.voice) : card ? (m > 11 ? [.3, 1] : [.6, 2]) : [3, 12], listen = !ear ? [0, 0] : pace.ear ? near(pace.ear) : [4, 15];
  const speed = pace.learn ? near(pace.learn) : card ? (m > 15 ? [3, 9] : m > 7 ? [1.5, 5] : [.7, 3]) : [.1, .3];
  /* A sentence lasts four seconds and a half on average; one in ten is read twice. */
  const slower = 1 + (T.impostazioni?.rest || 0) / 100, read = [0, 1].map(i => lines * 1.1 * (4.5 * voice[i] * slower + listen[i])), learn = [steps / speed[1] * slower, steps / speed[0] * slower];
  return { read, learn, all: [read[0] + learn[0], read[1] + learn[1]], known: { read: !!pace.voice && (!ear || !!pace.ear), learn: !!pace.learn } };
}
function timeRange([a, b]) {
  if (b < 5400) { const five = s => Math.max(5, Math.round(s / 300) * 5), x = five(a), y = five(b); return x === y ? _(`circa ${x} minuti`, `about ${x} minutes`) : _(`${x}-${y} minuti`, `${x}-${y} minutes`) }
  const half = s => Math.max(.5, Math.round(s / 1800) / 2), x = half(a), y = half(b), one = v => num(v, v % 1 ? 1 : 0); if (y > 48) return _(`${Math.max(1, Math.round(a / 86400))}-${Math.round(b / 86400)} giorni`, `${Math.max(1, Math.round(a / 86400))}-${Math.round(b / 86400)} days`); return x === y ? _(`circa ${one(x)} ore`, `about ${one(x)} hours`) : _(`${one(x)}-${one(y)} ore`, `${one(x)}-${one(y)} hours`);
}
/* Before making it and after: where the result works, and where it does not. */
const engineWhere = () => el('div', {}, el('h3', {}, _('Dove la potrai usare', 'Where you can use it')), el('ul', { class: 'where' }, [
  [1, _('Siti e app web', 'Websites and web apps'), _('Nei browser recenti (Chrome, Edge, Firefox, Safari) su Windows, Mac, Linux e telefoni. È una cartella da mettere tra i file del sito.', 'In recent browsers (Chrome, Edge, Firefox, Safari) on Windows, Mac, Linux and phones. It is a folder to put among the files of the site.')],
  [1, _('Programmi e app costruiti con tecnologie web', 'Programs and apps built with web technology'), _('Per esempio con Electron o Tauri sul computer, o con Capacitor sul telefono.', 'For example with Electron or Tauri on a computer, or with Capacitor on a phone.')],
  [0, _('Voce di sistema', 'System voice'), _('Non compare tra le voci di Windows, Chrome, Android o iPhone, e i lettori di schermo non la vedono.', 'It does not appear among the voices of Windows, Chrome, Android or iPhone, and screen readers do not see it.')],
  [0, _('Programmi di altro tipo, come Unity o app native', 'Other programs, such as Unity or native apps'), _('Lì conviene usare file audio, registrati nello Studio o chiesti a un agente.', 'There it is better to use audio files, recorded in the Studio or asked to an agent.')],
].map(([ok, t, d]) => el('li', {}, el('span', { class: ok ? 'yes' : 'no', role: 'img', 'aria-label': ok ? _('Sì', 'Yes') : 'No' }, ok ? '✓' : '✕'), el('span', {}, el('b', {}, t), el('small', {}, d))))));
const engineBusy = v => S.workshop?.busy && S.workshop.now.voice === v.nome;
const longTime = s => s < 90 ? _('un minuto', 'a minute') : s < 5400 ? _(`${Math.round(s / 60)} minuti`, `${Math.round(s / 60)} minutes`) : _(`${num(s / 3600, 1)} ore`, `${num(s / 3600, 1)} hours`);

/* The pace of the last few minutes says how long is left. */
function engineLeft(n) {
  const key = n.voice + n.phase, now = Date.now(); if (enginePace[0]?.key !== key || enginePace.at(-1).done > n.done) enginePace = [];
  if (enginePace.at(-1)?.done !== n.done) enginePace.push({ key, done: n.done, at: now }); if (enginePace.length > 60) enginePace.shift();
  const a = enginePace[0], b = enginePace.at(-1); return enginePace.length > 3 && b.done > a.done ? (n.total - n.done) * (b.at - a.at) / 1000 / (b.done - a.done) : null;
}
function engineProgress() {
  const n = S.workshop.now, d = S.workshop.download, left = n.phase === 'read' || n.phase === 'learn' ? engineLeft(n) : null, share = n.phase === 'tools' ? (d.totali ? d.fatti / d.totali : 0) : n.total ? n.done / n.total : 0;
  const steps = [['tools', _('Strumenti', 'Tools')], ['setup', _('Preparazione', 'Setup')], ['read', _('Lettura', 'Reading')], ['learn', _('Addestramento', 'Training')]], at = steps.findIndex(x => x[0] === n.phase);
  const what = { tools: _(`Scarico gli strumenti, solo la prima volta: ${gb(d.fatti)} di ${gb(d.totali)}`, `Downloading the tools, only the first time: ${gb(d.fatti)} of ${gb(d.totali)}`),
    setup: _('Preparo il programma di addestramento, solo la prima volta. Scarica circa 3 GB.', 'Preparing the training program, only the first time. It downloads about 3 GB.'),
    read: _(`La voce legge le frasi da cui imparare: ${n.done} di ${n.total}`, `The voice reads the sentences to learn from: ${n.done} of ${n.total}`),
    learn: _(`La voce istantanea impara: passo ${n.done} di ${n.total}`, `The instant voice is learning: step ${n.done} of ${n.total}`) }[n.phase] || _('Mi fermo…', 'Stopping…');
  return [el('ol', { class: 'stages' }, steps.map(([k, t], i) => el('li', { 'aria-current': i === at ? 'step' : null, class: i < at ? 'done' : null }, t))), el('progress', { max: 1, value: share, 'aria-label': what }),
    S.fase === 'riposo' || n.heat ? el('p', { class: 'aiuto' }, restingLine(n.heat ? { heat: n.heat } : S)) : null,
    el('p', {}, what, left ? el('span', { class: 'aiuto' }, _(`, ancora circa ${longTime(left)}`, `, about ${longTime(left)} left`)) : null)];
}
/* Reads with the engine of this moment, through the very files an app would use. */
async function instantVoice(v, ready) {
  if (instant?.key !== v.nome + ready) { instant?.voice?.close(); const { loadVoice } = await import(`/engine/${v.nome}/voxarium-voice.js?${ready}`); instant = { key: v.nome + ready, voice: await loadVoice(`/engine/${v.nome}/`) } }
  return instant.voice;
}
function engineTry(v, e) {
  const text = el('textarea', { rows: 3, class: 'battutalibera', value: instantText || _('Ciao! Scrivi qualunque cosa e la leggo subito.', 'Ciao! Scrivi qualunque cosa e la leggo subito.'), 'aria-label': _('Testo da leggere', 'Text to read'), oninput: () => { instantText = text.value; alza(text) } }), now = el('p', { class: 'aiuto', role: 'status' });
  const speed = el('input', { type: 'range', min: .6, max: 1.6, step: .05, value: 1 });
  return el('div', { class: 'instant' }, text, el('div', { class: 'fila' },
    el('button', { class: 'tasto', onclick: prova(async () => { zitto(); now.textContent = instant?.key === v.nome + e.ready ? '' : _('Carico la voce, solo la prima volta…', 'Loading the voice, only the first time…'); const voice = await instantVoice(v, e.ready), t = performance.now(); let first = true; now.textContent = ''; voice.speak(text.value, { speed: +speed.value, onSentence: s => { now.textContent = first ? _(`Ha iniziato dopo ${num((performance.now() - t) / 1000, 1)} secondi.`, `It started after ${num((performance.now() - t) / 1000, 1)} seconds.`) : ''; first = false } }).catch(x => avvisa(x.message)) }) }, _('Leggi subito', 'Read now')),
    el('button', { class: 'bordo', onclick: () => instant?.voice.stop() }, _('Ferma', 'Stop')), el('label', { class: 'howmany' }, _('Velocità', 'Speed'), speed)), now);
}
/* The three sizes with their time, then what the time is made of. */
function engineSizes() {
  const known = engineCard?.pace, about = el('p', { class: 'aiuto' }), box = el('div', { class: 'sizes', role: 'group', 'aria-label': _('Quante frasi', 'How many sentences') });
  const tell = () => {
    if (!known) return about.replaceChildren(_('Guardo com’è fatto questo computer…', 'Looking at this computer…')); const t = engineTime(engineLines), c = engineCard.card, sure = t.known;
    about.replaceChildren(c ? _(`Su questo computer, con ${c.name} da ${Math.round(c.memory)} GB: `, `On this computer, with ${c.name}, ${Math.round(c.memory)} GB: `) : _('Su questo computer, senza una scheda grafica NVIDIA: ', 'On this computer, without an NVIDIA graphics card: '), _(`lettura delle frasi ${timeRange(t.read)}, addestramento ${timeRange(t.learn)}. `, `reading the sentences ${timeRange(t.read)}, training ${timeRange(t.learn)}. `),
      sure.read && sure.learn ? _('Sono tempi misurati qui. ', 'These times were measured here. ') : sure.read ? _('La lettura è misurata qui; l’addestramento è una stima larga, perché non è mai stato fatto su questo computer. ', 'Reading was measured here; training is a wide guess, because it was never done on this computer. ') : _('È una stima larga: diventa precisa dopo le prime registrazioni. ', 'This is a wide guess: it becomes precise after the first recordings. '),
      engineCard.tools ? '' : _('La prima volta si scaricano anche circa 4 GB di strumenti. ', 'The first time about 4 GB of tools are downloaded too. '), _('Durante il lavoro vedrai quanto manca davvero.', 'While it works you will see how long is really left.'));
  };
  box.append(...ENGINE_SIZES().map(([n, t, d]) => el('button', { type: 'button', 'aria-pressed': String(n === engineLines), onclick: x => { engineLines = n; box.querySelectorAll('button').forEach(b => b.setAttribute('aria-pressed', String(b === x.currentTarget))); tell() } }, el('b', {}, t), known ? el('span', { class: 'time' }, timeRange(engineTime(n).all)) : null, el('small', {}, d))));
  tell(); return el('div', { style: 'display:grid;gap:.7rem' }, box, about, known && !engineCard.card ? el('p', { class: 'male' }, _('Senza una scheda NVIDIA conviene farla su un altro computer.', 'Without an NVIDIA card it is better to make it on another computer.')) : null);
}
function enginePanel(v) {
  const e = v.engine, busy = engineBusy(v), error = S.workshop?.now.voice === v.nome && S.workshop.now.error, any = S.workshop?.busy;
  const person = !v.descrizione, agreed = el('input', { type: 'checkbox' });
  const go = lines => prova(async () => { if (lines && person && !agreed.checked) { agreed.focus(); throw Error(_('Conferma che la persona è d’accordo.', 'Confirm that the person agrees.')) } await api('engine_start', { voce: v.nome, lines, permission: agreed.checked }); enginePace = []; T = await api('tutto'); await guarda(); disegna() });
  const box = el('section', { class: 'foglio engine', id: 'engine' }, el('h2', {}, _('Voce istantanea', 'Instant voice'), ' ', el('small', { class: 'aiuto' }, _('sperimentale', 'experimental'))));
  if (v.lingua !== 'it') { box.append(el('p', { class: 'aiuto' }, _('Una versione leggera della voce, che legge qualunque testo subito e senza scheda grafica, anche dentro le tue app. Per ora esiste solo per le voci italiane.', 'A light version of the voice that reads any text at once and without a graphics card, also inside your apps. For now it exists only for Italian voices.'))); return box }
  if (e?.ready) box.append(el('p', { class: 'aiuto' }, _('Legge qualunque testo subito, senza registrare nulla.', 'It reads any text at once, with nothing to record.')), engineTry(v, e));
  if (busy) { box.append(el('div', { class: 'now' }, engineProgress()), el('div', { class: 'fila' }, el('button', { class: 'bordo', onclick: prova(async () => { await api('engine_stop'); await guarda() }) }, _('Metti in pausa', 'Pause')), el('span', { class: 'aiuto' }, _('Puoi chiudere la finestra. Durante l’addestramento le altre registrazioni aspettano.', 'You can close the window. During the training other recordings wait.')))); return box }
  if (error) box.append(el('p', { class: 'male' }, error), S.workshop.now.details ? el('details', {}, el('summary', {}, _('Dettagli tecnici', 'Technical details')), el('pre', { class: 'codice' }, S.workshop.now.details)) : '');
  const remove = el('button', { class: 'piano', disabled: any, onclick: () => conferma(_('Eliminare la voce istantanea?', 'Delete the instant voice?'), _('Si cancellano il motore e le frasi registrate per crearlo. La voce resta, e così le app che lo usano già.', 'The engine and the sentences recorded to make it are deleted. The voice stays, and so do the apps that already use it.'), _('Elimina', 'Delete'), async () => { instant?.voice.close(); instant = null; await api('engine_remove', { voce: v.nome }); T = await api('tutto'); disegna() }) }, _('Elimina', 'Delete'));
  if (e && (e.read < e.lines || e.step < e.steps)) {
    box.append(el('p', {}, e.step ? _(`In pausa al passo ${e.step} di ${e.steps}.`, `Paused at step ${e.step} of ${e.steps}.`) : _(`In pausa: lette ${e.read} frasi su ${e.lines}.`, `Paused: ${e.read} sentences read out of ${e.lines}.`)), el('div', { class: 'fila' }, el('button', { class: e.ready ? 'bordo' : 'tasto', disabled: any, onclick: go(0) }, _('Riprendi', 'Resume')), remove));
  } else if (!e) {
    if (engineCard === undefined) { engineCard = null; api('engine_card').then(x => { engineCard = x; if (vista === 'voce') $('#engine')?.replaceWith(enginePanel(T.voci.find(x => x.nome === arg) || v)) }).catch(() => engineCard = {}) }
    box.append(el('p', {}, _('Una versione leggera di questa voce, che legge qualunque testo subito e senza scheda grafica. La metti nelle tue app e non devi più registrare le battute una per una. Recita meno: legge in tono neutro.', 'A light version of this voice that reads any text at once and without a graphics card. Put it in your apps and stop recording line by line. It acts less: it reads in a neutral tone.')),
      el('p', { class: 'aiuto' }, _('Si crea una volta sola: la voce legge molte frasi, poi il motore impara da lei. Servono circa 12 GB liberi, e puoi mettere in pausa quando vuoi.', 'It is made once: the voice reads many sentences, then the engine learns from it. It needs about 12 GB of free space, and you can pause at any time.')),
      engineCard?.trains === false ? el('p', { class: 'male' }, _('Su Mac non si può ancora creare: serve un computer Windows o Linux con una scheda grafica NVIDIA. La voce creata lì funziona anche nei browser del Mac.', 'It can’t be made on a Mac yet: it needs a Windows or Linux computer with an NVIDIA graphics card. The voice made there works in the browsers of a Mac too.')) : engineSizes(),
      engineCard?.trains === false ? '' : person ? el('label', { class: 'spunta agreed' }, agreed, el('span', {}, _('È la mia voce, oppure la persona sa che ne nascerà una versione capace di dire qualunque testo dentro le app, ed è d’accordo.', 'It is my voice, or the person knows that this makes a version able to say any text inside apps, and agrees.'))) : '',
      engineCard?.trains === false ? '' : el('div', {}, el('button', { class: 'tasto', disabled: any, onclick: x => go(engineLines)(x) }, _('Crea la voce istantanea', 'Make the instant voice'))), engineWhere());
    if (any) box.append(el('p', { class: 'aiuto' }, _('Se ne sta già preparando un’altra: una alla volta.', 'Another one is being prepared: one at a time.')));
  } else box.append(el('div', { class: 'fila' }, remove));
  if (e?.ready) {
    const code = `import { loadVoice } from './voice/voxarium-voice.js';\n\nconst voice = await loadVoice();\nbutton.onclick = () => voice.speak('Ciao!');`;
    box.append(engineWhere());
    box.append(el('h3', {}, _('Nella tua app', 'In your app')), el('p', { class: 'aiuto' }, _('Scarica la cartella, mettila tra i file pubblici della tua app web e usa queste righe. Funziona anche senza internet. Dentro c’è un README con tutte le opzioni. Il suono porta il segno invisibile che lo dichiara sintetico, ma chi usa l’app deve anche saperlo: scrivilo.', 'Download the folder, put it among the public files of your web app and use these lines. It works without the internet too. Inside there is a README with every option. The sound carries the inaudible mark that says it is synthetic, but the people who use the app must know it too: write it.')), el('pre', { class: 'codice' }, code),
      el('div', { class: 'fila' }, el('button', { class: 'tasto', onclick: prova(() => saveFile(`/engine-zip/${v.nome}`)) }, _('Scarica per la tua app', 'Download for your app')), el('span', { class: 'aiuto' }, _('Oppure chiedi a Claude: «metti la voce istantanea di ', 'Or ask Claude: “put the instant voice of ') + bello(v.nome) + _(' in questa app».', ' in this app”.'))));
  }
  return box;
}
/* The numbers move by themselves; the page is drawn again only when the stage changes. */
function paintEngine(before) {
  if (vista !== 'voce' || !$('#engine')) return; const v = T.voci.find(x => x.nome === arg); if (!v) return;
  const stage = s => JSON.stringify([s?.workshop?.busy, s?.workshop?.now.voice, s?.workshop?.now.error]);
  if (stage(before) !== stage(S)) return void api('tutto').then(t => { T = t; const now = T.voci.find(x => x.nome === arg); if (vista === 'voce' && now && !$('#engine').contains(document.activeElement?.closest('textarea'))) $('#engine').replaceWith(enginePanel(now)) });
  if (engineBusy(v)) { const b = $('#engine .now'); if (b) metti(b, ...engineProgress()) }
}
