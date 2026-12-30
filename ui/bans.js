/* The recordings a voice must not make again, and how to lift each ban. */
let bansOpen = false;
function bansPanel(v) {
  const l = [...v.bans || []].reverse(); if (!l.length) return null;
  const lift = id => prova(async () => { zitto(); await api('unban', { voce: v.nome, id }); T = await api('tutto'); disegna() });
  const one = b => el('li', { class: 'ban-row' }, b.shape ? tratto(b.shape, { w: 240, h: 60, suona: `/ban/${v.nome}/${b.id}`, etichetta: _('Ascolta la versione bandita', 'Listen to the banned take') }) : null,
    el('div', {}, el('p', { class: 'withtone' }, maschera(b.tone), el('b', {}, nomeTono(b.tone))), el('p', { class: 'dire' }, b.text),
      el('p', { class: 'aiuto' }, _(`Aderenza ${num(b.adherence, 1)}, rifinitura ${b.steps}, seme ${b.seed}. `, `Adherence ${num(b.adherence, 1)}, polish ${b.steps}, seed ${b.seed}. `), new Date(b.when).toLocaleDateString(EN ? 'en' : 'it', { day: 'numeric', month: 'long' }), b.model && b.model !== T.modello?.id ? _(', con un altro modello', ', with another model') : '')),
    el('button', { class: 'bordo', onclick: lift(b.id) }, _('Togli il ban', 'Lift the ban')));
  return el('details', { class: 'foglio', id: 'bans', open: bansOpen, ontoggle: e => bansOpen = e.currentTarget.open }, el('summary', {}, _(`Versioni bandite: ${l.length}`, `Banned takes: ${l.length}`)),
    el('div', { style: 'display:grid;gap:1rem' }, el('p', { class: 'aiuto' }, _('Con questi parametri la voce suonava male. Per lo stesso tono Voxarium ne prova altri, un po’ meno teatrali e più rifiniti, e non ripete mai la stessa registrazione. Se togli un ban, quei parametri tornano disponibili.', 'With these settings the voice sounded bad. For the same tone Voxarium tries others, a little less theatrical and more polished, and never repeats the same recording. If you lift a ban, those settings are available again.')),
      el('ul', { class: 'bans' }, l.map(one)), l.length > 1 ? el('div', {}, el('button', { class: 'piano', onclick: () => conferma(_('Togliere tutti i ban?', 'Lift every ban?'), _('Le registrazioni bandite si cancellano e tutti i parametri tornano disponibili.', 'The banned recordings are deleted and all settings are available again.'), _('Togli tutti', 'Lift all'), async () => { await api('unban', { voce: v.nome, id: '' }); T = await api('tutto'); disegna() }) }, _('Togli tutti i ban', 'Lift every ban'))) : null));
}
