/* How much work goes into each recording: time on this computer, and what it costs to the sound. */
const PRODUCTION = () => [['draft', _('Bozza', 'Draft'), 4, _('Per ascoltare un copione in fretta, non per pubblicare. Una sola versione per battuta, e nessuno controlla le parole.', 'To hear a script in a hurry, not to publish. One take for each line, and nobody checks the words.')],
  ['quick', _('Rapida', 'Quick'), 6, _('Per molte frasi, quando il tempo conta più delle sfumature.', 'For many lines, when time matters more than nuance.')],
  ['voice', _('Come la voce', 'As the voice'), 0, _('La qualità piena, con la rifinitura scelta per ogni voce e ogni tono.', 'Full quality, with the polish chosen for each voice and tone.')]];
const stepsFor = (id, own) => ({ draft: Math.min(own, 4), quick: Math.min(own, 6), voice: own })[id];
/* Measured with VoxCPM2, ten recordings for each of two voices: see docs/user-guide.md. Steps, then clean sound, likeness to the sample and right words, where 100 is
   the best of all. Above ten steps nothing changes. */
const MEASURED = [[4, 84, 91, 92], [6, 97, 98, 98], [10, 100, 100, 100]];
/* The part of the time that does not depend on the steps, as a number of steps: it was 9 for one voice and 17 for the other. */
const FIXED = 13;
const between = (n, at) => { const i = MEASURED.findIndex(m => m[0] >= n); if (i <= 0) return MEASURED[i < 0 ? MEASURED.length - 1 : 0][at]; const [a, b] = [MEASURED[i - 1], MEASURED[i]]; return a[at] + (b[at] - a[at]) * (n - a[0]) / (b[0] - a[0]) };
/* Seconds of work for a second of voice: measured here for these very steps, or worked out from the closest ones. */
function paceAt(steps) {
  const p = engineCard?.pace, seen = Object.entries(p?.steps?.[S.model] || {}).map(([k, v]) => [+k, v]); const exact = seen.find(x => x[0] === steps); if (exact) return { each: exact[1], exact: true };
  const near = seen.sort((a, b) => Math.abs(a[0] - steps) - Math.abs(b[0] - steps))[0] || (p?.voice ? [10, p.voice] : null);
  return near ? { each: near[1] * (FIXED + steps) / (FIXED + near[0]), exact: false } : null;
}
const shortTime = s => s < 90 ? _(`${s < 10 ? num(s, 1) : Math.round(s)} secondi`, `${s < 10 ? num(s, 1) : Math.round(s)} seconds`) : _(`${num(s / 60, s < 600 ? 1 : 0)} minuti`, `${num(s / 60, s < 600 ? 1 : 0)} minutes`);
const trials = {};

function productionPanel(o, voice, changed) {
  const box = el('div', { class: 'production' }), v = () => voiceOf(voice()) || T.voci[0], stepped = !T.modello || /^voxcpm2/.test(T.modello.id || S.model || '');
  const own = () => v()?.tuning?.steps || 10, state = () => trials[v()?.nome + '/' + S.model] ??= { takes: {}, busy: false };
  const line = () => esempi(v()?.lingua || 'it', 'narratore')[0];
  const compare = prova(async () => {
    const st = state(), name = v().nome, seed = Math.floor(Math.random() * 2 ** 31); st.busy = true; st.takes = {}; paint();
    try {
      for (const [id] of PRODUCTION()) { const steps = stepsFor(id, own()), same = Object.values(st.takes).find(t => t.steps === steps); if (same) { st.takes[id] = same; continue }
        const r = await api('prova', { voce: name, testo: line(), tono: 'narratore', indicazione: '', lingua: v().lingua, tuning: { ...v().tuning, steps, seed } }); st.takes[id] = { id: r.id, steps } }
      await guarda();
      for (;;) { let left = 0; for (const t of Object.values(st.takes)) if (!t.segno) { Object.assign(t, await api('esito_prova', { id: t.id }) || {}, { id: t.id }); if (!t.segno) left++ } engineCard = await api('engine_card'); if (box.isConnected) paint(); if (!left) break; if (!S.titolo && !S.coda) throw Error(S.errore || _('La prova si è fermata.', 'The test stopped.')); await new Promise(f => setTimeout(f, 500)); await guarda() }
    } finally { st.busy = false; for (const k in st.takes) if (!st.takes[k].segno) delete st.takes[k]; if (box.isConnected) paint() }
  });
  const bar = (label, n) => el('div', { class: 'score' }, el('span', {}, label, el('b', {}, Math.round(n) + '%')), el('div', { class: 'meter', role: 'img', 'aria-label': `${label}: ${Math.round(n)} ${_('su 100', 'out of 100')}` }, el('i', { style: `width:${n}%` })));
  const paint = () => {
    if (v()) box.style.setProperty('--v', inchiostro(v().nome)); const st = state(), slower = 1 + (T.impostazioni.rest || 0) / 100;
    metti(box, el('div', { class: 'speeds', role: 'group', 'aria-label': _('Velocità di produzione', 'Production speed') }, PRODUCTION().map(([id, name, , help]) => {
      const steps = stepsFor(id, own()), p = paceAt(steps), ear = id === 'draft' || !engineCard?.ear ? 0 : engineCard.pace?.ear || 0, take = st.takes[id];
      /* Thirty seconds of voice are about six lines. */
      const time = p && p.each * 30 * slower + ear * 6;
      return el('div', { class: 'speed' + ((o.production || 'voice') === id ? ' chosen' : '') }, el('button', { type: 'button', 'aria-pressed': String((o.production || 'voice') === id), onclick: () => { if (id === 'voice') delete o.production; else o.production = id; changed(); paint() } },
        el('b', {}, name), el('strong', {}, time ? (p.exact ? '' : _('circa ', 'about ')) + shortTime(time) : _('tempo da misurare', 'time to be measured')), el('span', {}, help),
        stepped ? [bar(_('Pulizia del suono', 'Clean sound'), between(steps, 1)), bar(_('Fedeltà alla voce', 'True to the voice'), between(steps, 2)), bar(_('Parole giuste', 'Right words'), between(steps, 3))] : null),
        take?.segno ? tratto(take.segno, { w: 240, h: 54, suona: `/prova/${take.id}`, etichetta: _('Ascolta la prova: ', 'Listen to the test: ') + name }) : take ? el('p', { class: 'aiuto' }, _('Registro…', 'Recording…')) : null);
    })), el('p', { class: 'aiuto' }, stepped ? _('Il tempo è per produrre una traccia di 30 secondi su questo computer, a modello già caricato. Le percentuali sono rispetto alla qualità piena. Cambia solo ciò che registri da ora in poi.', 'The time is what a 30-second track takes on this computer, once the model is loaded. The percentages are relative to full quality. Only what you record from now on changes.') : _(`${T.modello.name} non ha livelli di rifinitura: lavora sempre alla stessa velocità. Qui cambiano solo le versioni e il controllo delle parole della bozza.`, `${T.modello.name} has no levels of polish: it always works at the same speed. Only the takes and the word check of the draft change here.`)),
      v() && stepped ? el('div', {}, el('button', { class: 'bordo', disabled: st.busy, 'aria-busy': st.busy ? 'true' : null, onclick: compare }, st.busy ? _('Registro le prove…', 'Recording the tests…') : Object.keys(st.takes).length ? _('Rifai il confronto', 'Compare again') : _(`Confronta qui, con la voce di ${bello(v().nome)}`, `Compare here, with the voice of ${bello(v().nome)}`))) : null);
  };
  paint(); if (!engineCard) api('engine_card').then(r => { engineCard = r; if (box.isConnected) paint() }).catch(() => { });
  return box;
}
