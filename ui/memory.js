/* What a voice learned from its corrections, and how to spare the graphics card. */
const REASONS = () => [
  ['croaky', _('Gracchia o è robotica', 'Croaky or robotic'), _('Evito quei parametri', 'Those settings are avoided')],
  ['too_acted', _('Troppo teatrale', 'Too theatrical'), _('Sarà più naturale', 'It will be more natural')],
  ['too_flat', _('Troppo piatta', 'Too flat'), _('Sarà più espressiva', 'It will be more expressive')],
  ['too_fast', _('Troppo veloce', 'Too fast'), _('Parlerà più piano', 'It will speak more slowly')],
  ['too_slow', _('Troppo lenta', 'Too slow'), _('Parlerà più in fretta', 'It will speak faster')],
  ['not_the_voice', _('Non sembra lei', 'Not like the voice'), _('Resterà più vicina al campione', 'It will stay closer to its sample')],
  ['wrong_words', _('Parole sbagliate', 'Wrong words'), _('Conviene sistemare la pronuncia', 'Better to fix the pronunciation')],
  ['other', _('Altro', 'Something else'), _('Vale la nota', 'See the note')]];
/* The reasons as labels: one at a time, or none. */
function reasonChips(chosen, changed, skip = []) {
  const box = el('div', { class: 'toni', role: 'group', 'aria-label': _('Che cosa non andava', 'What was wrong') });
  const paint = () => metti(box, REASONS().filter(r => !skip.includes(r[0])).map(([k, t]) => el('button', { type: 'button', 'aria-pressed': String(chosen === k), onclick: () => { chosen = chosen === k ? '' : k; paint(); changed(chosen) } }, t)));
  paint(); return box;
}
const noteField = (value, changed) => { const i = el('input', { maxLength: 300, value, placeholder: _('Per esempio: i nomi dei luoghi vanno detti con calma', 'For example: say the names of places calmly'), oninput: () => changed(i.value) }); return i };

/* Before throwing a recording away: a word on what was wrong is what the voice learns from. */
function askWhy(voice, tone, go) {
  let reason = 'croaky', note = '';
  const after = el('p', { class: 'aiuto', role: 'status' }), say = () => after.textContent = (REASONS().find(r => r[0] === reason)?.[2] || _('Evito quei parametri', 'Those settings are avoided')) + _(`, per il tono ${nomeTono(tone).toLowerCase()}.`, `, for the ${nomeTono(tone).toLowerCase()} tone.`); say();
  dialogo(_('Che cosa non andava?', 'What was wrong?'), [el('p', {}, _(`La registrazione si scarta, e ${bello(voice)} se lo ricorda per le prossime.`, `The recording is discarded, and ${bello(voice)} remembers it for the next ones.`)), reasonChips(reason, x => { reason = x; say() }), after,
    el('label', { class: 'campo' }, el('b', {}, _('Una nota, se serve', 'A note, if it helps')), noteField('', x => note = x))], _('Scarta e registra di nuovo', 'Discard and record again'), () => { if (reason === 'other' && !note.trim()) throw Error(_('Scrivi nella nota che cosa non andava.', 'Write in the note what was wrong.')); return go(reason || 'croaky', note) });
}

let memoryOpen = false; const memoryDraft = {};
function memoryPanel(v) {
  const l = [...v.memory || []].reverse(), active = l.filter(x => !x.settled).length, d = memoryDraft[v.nome] ??= { tone: '', reason: '', note: '' };
  const again = async () => { T = await api('tutto'); disegna() }, tone = scelta([['', _('Tutti i toni', 'Every tone')], ...Object.keys(T.toni).map(t => [t, nomeTono(t)])], d.tone, { onchange: () => d.tone = tone.value });
  const one = x => { const r = REASONS().find(r => r[0] === x.reason); return el('li', { class: 'lesson' + (x.settled ? ' settled' : '') }, x.tone ? maschera(x.tone) : el('span', { class: 'anytone', 'aria-hidden': 'true' }, '∗'),
    el('div', {}, el('p', {}, el('b', {}, x.tone ? nomeTono(x.tone) : _('Tutti i toni', 'Every tone')), x.reason === 'other' ? '' : ': ' + r[1].toLowerCase()), x.note ? el('p', { class: 'dire' }, x.note) : null,
      el('p', { class: 'aiuto' }, x.settled ? _('Già compresa nella ripresa che hai scelto per questo tono', 'Already part of the take you chose for this tone') : x.reason === 'other' ? _('La leggono gli agenti prima di far recitare questa voce', 'Agents read it before they direct this voice') : r[2], '. ', x.by === 'agent' ? _('Aggiunta da un agente, ', 'Added by an agent, ') : '', new Date(x.when).toLocaleDateString(EN ? 'en' : 'it', { day: 'numeric', month: 'long' }))),
    el('button', { class: 'bordo', 'aria-label': _('Dimentica questa correzione', 'Forget this correction'), onclick: prova(async () => { await api('forget', { voce: v.nome, id: x.id }); await again() }) }, _('Dimentica', 'Forget'))) };
  return el('details', { class: 'foglio', id: 'memory', open: memoryOpen, ontoggle: e => memoryOpen = e.currentTarget.open }, el('summary', {}, _('Che cosa ha imparato', 'What it learned') + (active ? `: ${active}` : '')),
    el('div', { style: 'display:grid;gap:1.1rem' }, el('p', { class: 'aiuto' }, _('Le correzioni che dai a questa voce, qui o attraverso un agente, valgono per tutto ciò che registrerà da ora in poi. Ciò che è già registrato non cambia.', 'The corrections you give this voice, here or through an agent, count for whatever it records from now on. What is already recorded does not change.')),
      l.length ? el('ul', { class: 'bans' }, l.map(one)) : null,
      el('div', { class: 'teach' }, el('h3', {}, _('Aggiungi una correzione', 'Add a correction')), el('label', { class: 'campo' }, el('b', {}, _('Tono', 'Tone')), tone), el('div', { class: 'campo' }, el('b', {}, _('Come suona adesso', 'How it sounds now')), reasonChips(d.reason, x => d.reason = x, ['croaky', 'wrong_words', 'other'])),
        el('label', { class: 'campo' }, el('b', {}, _('Nota per gli agenti (facoltativa)', 'Note for the agents (optional)')), noteField(d.note, x => d.note = x)),
        el('div', { class: 'fila' }, el('button', { class: 'tasto', onclick: prova(async () => { if (!d.reason && !d.note.trim()) throw Error(_('Scegli come suona adesso, oppure scrivi una nota.', 'Choose how it sounds now, or write a note.')); await api('remember', { voce: v.nome, tono: d.tone, reason: d.reason, note: d.note }); memoryDraft[v.nome] = null; await again() }) }, _('Ricorda', 'Remember')),
          l.length > 1 ? el('button', { class: 'piano', onclick: () => conferma(_('Dimenticare tutto?', 'Forget everything?'), _(`${bello(v.nome)} torna a recitare come prima delle correzioni. Le versioni bandite restano.`, `${bello(v.nome)} goes back to how it was before the corrections. Banned takes stay.`), _('Dimentica tutto', 'Forget everything'), async () => { await api('forget', { voce: v.nome, id: '' }); await again() }) }, _('Dimentica tutto', 'Forget everything')) : null))));
}

/* ---------- pauses for the graphics card ---------- */
const RESTS = () => [[0, _('Mai', 'Never')], [50, _('Brevi', 'Short')], [100, _('Lunghe', 'Long')]];
function restCard() {
  const i = T.impostazioni, box = el('div', { class: 'restcard' }), heat = el('p', { class: 'aiuto', role: 'status' });
  const save = c => prova(async () => { await api('impostazioni', c); Object.assign(i, c); paint() });
  const paint = () => {
    const top = el('input', { type: 'range', min: 55, max: 85, step: 1, value: i.hottest || 75, 'aria-label': _('Temperatura massima', 'Highest temperature') }), out = el('output', {}, `${i.hottest || 75} °C`), on = el('input', { type: 'checkbox', checked: i.hottest > 0 });
    top.oninput = () => out.textContent = `${top.value} °C`; top.onchange = save({ get hottest() { return +top.value } }); on.onchange = save({ get hottest() { return on.checked ? +top.value : 0 } });
    metti(box, el('div', { class: 'campo' }, el('b', {}, _('Pause tra una registrazione e l’altra', 'Pauses between recordings')), el('div', { class: 'segments', role: 'group' }, RESTS().map(([n, t]) => el('button', { type: 'button', 'aria-pressed': String(i.rest === n), onclick: save({ rest: n }) }, t))),
        el('p', { class: 'aiuto' }, i.rest ? _(`La scheda riposa ${i.rest === 50 ? 'metà del' : 'quanto il'} tempo in cui ha lavorato: tutto richiede ${i.rest === 50 ? 'una volta e mezza il' : 'il doppio del'} tempo.`, `The card rests for ${i.rest === 50 ? 'half' : 'as long as'} the time it worked: everything takes ${i.rest === 50 ? 'one and a half times' : 'twice'} as long.`) : _('La scheda lavora senza fermarsi, il più in fretta possibile.', 'The card works without stopping, as fast as it can.'))),
      el('div', { class: 'campo' }, el('label', { class: 'spunta' }, on, _('Aspetta se la scheda è troppo calda', 'Wait when the card is too hot')), i.hottest ? el('label', { class: 'cursore' }, el('span', {}, _('Temperatura massima', 'Highest temperature'), out), top) : null, heat));
  };
  paint(); api('gpu_heat').then(r => heat.textContent = r.heat == null ? _('Su questo computer non riesco a leggere la temperatura della scheda: usa le pause.', 'The temperature of the card can’t be read on this computer: use the pauses.') : _(`Adesso è a ${r.heat} °C.`, `It is at ${r.heat} °C now.`)).catch(() => { });
  return box;
}
const restingLine = s => s.heat ? _(`Aspetto che la scheda si raffreddi: è a ${s.heat} °C`, `Waiting for the card to cool down: it is at ${s.heat} °C`) : _(`Pausa per la scheda grafica, ancora ${Math.max(1, Math.ceil(s.rest))} s`, `The graphics card is resting, ${Math.max(1, Math.ceil(s.rest))} s left`);
