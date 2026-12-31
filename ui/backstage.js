/* What happens behind the scenes: the queue, where each thing can be taken out, and the technical log, to read and to send to whoever helps. */
const backstage = { queue: '', log: '', only: false, jobs: null, rows: null, count: null, entries: [], system: '' };
async function paintBackstage(root) {
  if (!root.firstChild) {
    backstage.queue = backstage.log = ''; backstage.jobs = el('div', { class: 'jobs' }); backstage.rows = el('div', { class: 'logrows', tabindex: 0, role: 'log', 'aria-label': _('Registro tecnico', 'Technical log') }); backstage.count = el('p', { class: 'aiuto', role: 'status' });
    root.append(el('div', { class: 'queuebox' }, el('div', { class: 'fila' }, el('h2', {}, _('In coda', 'In the queue')), backstage.count), backstage.jobs),
      el('div', { class: 'logbox' }, el('div', { class: 'fila' }, el('h2', {}, _('Registro tecnico', 'Technical log')), segments([[false, _('Tutto', 'All')], [true, _('Solo problemi', 'Problems only')]], backstage.only, v => { backstage.only = v; paintLog(true) }, _('Che cosa mostrare', 'What to show')),
        el('button', { type: 'button', class: 'bordo', onclick: exportLog }, _('Esporta', 'Export')), el('button', { type: 'button', class: 'piano', onclick: prova(async e => { const b = e.currentTarget; await navigator.clipboard.writeText(logText()); b.textContent = _('Copiato', 'Copied'); setTimeout(() => b.textContent = _('Copia', 'Copy'), 1500) }) }, _('Copia', 'Copy'))), backstage.rows));
  }
  const [queue, log] = await Promise.all([api('queue'), api('registro')]), q = JSON.stringify(queue) + EN;
  if (q !== backstage.queue) { backstage.queue = q; paintQueue(queue) }
  backstage.entries = log.entries; backstage.system = log.system; paintLog();
}

const queueName = i => i.file ? i.file : i.text !== undefined && i.project !== undefined ? i.text || _('Battuta eliminata', 'Deleted line') : i.tone ? nomeTono(i.tone) : i.key;
const queueAbout = i => i.file ? _('Battuta chiesta da un agente', 'Line asked by an agent') : i.project !== undefined ? [i.voice && bello(i.voice), i.tone && nomeTono(i.tone), i.project].filter(Boolean).join(', ') : i.voice ? _('Provino di ', 'Audition of ') + bello(i.voice) + ', ' + nomeLingua(i.language, true) : '';
function paintQueue(jobs) {
  const things = jobs.reduce((n, j) => n + Math.max(1, j.items.length), 0), remove = (job, key) => prova(async () => { try { await api('queue_remove', { job, key }) } finally { await guarda() } });
  backstage.count.textContent = !things ? '' : things === 1 ? _('Resta una registrazione.', 'One recording left.') : _(`Restano ${things} registrazioni.`, `${things} recordings left.`);
  if (!jobs.length) return backstage.jobs.replaceChildren(el('p', { class: 'aiuto' }, _('La coda è vuota. Qui vedrai i provini e le battute in attesa, e potrai toglierli.', 'The queue is empty. Auditions and lines that wait appear here, and you can take them out.')));
  backstage.jobs.replaceChildren(...jobs.map((j, n) => el('section', { class: 'job' + (j.running ? ' on' : '') },
    el('div', { class: 'jobtitle' }, el('b', {}, bello(j.title)), el('span', {}, j.running ? _('In corso', 'Running') : _('In attesa', 'Waiting')), j.running ? null : el('button', { type: 'button', class: 'piano', onclick: remove(j.job) }, j.items.length > 1 ? _('Togli tutti', 'Remove all') : _('Togli', 'Remove'))),
    j.items.length > 1 || j.running && j.items.length ? el('ol', {}, j.items.map((i, k) => el('li', { 'data-key': i.key }, el('span', { class: 'what' }, el('span', {}, queueName(i)), el('small', {}, queueAbout(i))),
      j.running && !k ? el('small', { class: 'now' }, _('Registro ora', 'Recording now')) : el('button', { type: 'button', class: 'piano', 'aria-label': _('Togli dalla coda: ', 'Remove from the queue: ') + queueName(i), onclick: remove(j.job, i.key) }, _('Togli', 'Remove'))))) : j.items.length ? el('p', { class: 'aiuto' }, queueName(j.items[0]) + (queueAbout(j.items[0]) ? ', ' + queueAbout(j.items[0]) : '')) : null)));
}

const logTime = (ms, day) => { const d = new Date(ms), two = n => String(n).padStart(2, '0'); return (day ? `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ` : '') + [d.getHours(), d.getMinutes(), d.getSeconds()].map(two).join(':') };
const logFrom = f => ({ app: 'Voxarium', engine: _('Motore', 'Engine'), training: _('Addestramento', 'Training') })[f] || f, logLevel = l => ({ error: _('Errore', 'Error'), warn: _('Avviso', 'Warning') })[l] || '';
function paintLog(force) {
  const list = backstage.entries.filter(e => !backstage.only || e.level !== 'info'), last = list.at(-1), key = [list.length, list[0]?.ms, last?.ms, last?.text, backstage.only, EN].join('|'); if (!force && key === backstage.log) return;
  const r = backstage.rows, end = !backstage.log || r.scrollHeight - r.scrollTop - r.clientHeight < 40; backstage.log = key;
  r.replaceChildren(...(list.length ? list.map(e => el('div', { class: 'entry ' + e.level }, el('time', {}, logTime(e.ms)), el('span', { class: 'from' }, logFrom(e.from)), el('span', { class: 'text' }, logLevel(e.level) ? el('b', {}, logLevel(e.level) + ' ') : null, e.text)))
    : [el('p', { class: 'aiuto' }, backstage.only ? _('Nessun problema registrato.', 'No problems recorded.') : _('Ancora nessun messaggio.', 'No messages yet.'))]));
  if (end) r.scrollTop = r.scrollHeight;
}
function logText() {
  const head = [`Voxarium ${S.app}${S.commit ? ` (${S.commit})` : ''}`, `System: ${backstage.system}`, `Model: ${S.model || '-'}`, `Graphics: ${S.gpu || '-'}`, `Exported: ${logTime(Date.now(), true)}`, ''];
  return [...head, ...backstage.entries.map(e => `${logTime(e.ms, true)}  ${e.level.toUpperCase().padEnd(5)}  ${e.from.padEnd(8)}  ${e.text.replace(/\n/g, '\n' + ' '.repeat(38))}`), ''].join('\n');
}
function exportLog() {
  const a = el('a', { href: URL.createObjectURL(new Blob(['\uFEFF' + logText()], { type: 'text/plain;charset=utf-8' })), download: `voxarium-log-${logTime(Date.now(), true).replace(' ', '_').replaceAll(':', '-')}.txt` });
  document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60000);
}
