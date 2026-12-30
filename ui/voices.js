/* The panel of the chosen voice, on the Voices page: first listen to it, then what can be done with it. And the same actions on its other pages. */
const ICONS = {
  play: '<path d="M8 5.2v13.6a1 1 0 0 0 1.5.86l11-6.8a1 1 0 0 0 0-1.72l-11-6.8A1 1 0 0 0 8 5.2z" fill="currentColor" stroke="none"/>',
  detail: '<circle cx="12" cy="8" r="3.6"/><path d="M4.8 20c.6-4 3.5-6 7.2-6s6.6 2 7.2 6"/>',
  shape: '<path d="M5 4v7M5 15v5M12 4v2M12 10v10M19 4v9M19 17v3"/><circle cx="5" cy="13" r="2"/><circle cx="12" cy="8" r="2"/><circle cx="19" cy="15" r="2"/>',
  pencil: '<path d="M4 20l.9-4L16.2 4.7a1.6 1.6 0 0 1 2.3 0l.8.8a1.6 1.6 0 0 1 0 2.3L8 19.1z"/><path d="M14.5 6.5l3 3"/>',
  bin: '<path d="M4.5 7h15M9.5 7V4.8h5V7M6.5 7l.9 12.2h9.2L17.5 7M10.2 10.5v5.5M13.8 10.5v5.5"/>',
  share: '<path d="M12 15V4M8 7.500L12 3.500l4 4M5 12.500V20h14v-7.500"/>', star: '<path d="M12 4l2.500 5.200 5.700.8-4.100 4 1 5.700-5.100-2.700-5.100 2.700 1-5.700-4.100-4 5.700-.8z"/>',
  stop: '<rect x="6.5" y="6.5" width="11" height="11" rx="1.5" fill="currentColor" stroke="none"/>',
  clean: '<path d="M12 3.5l1.8 5.7 5.7 1.8-5.7 1.8L12 18.5l-1.8-5.7L4.5 11l5.7-1.8zM19 16.5v4M17 18.5h4"/>',
  next: '<path d="M9.500 5.500l6.500 6.500-6.500 6.500"/>', back: '<path d="M14.500 5.500L8 12l6.500 6.500"/>',
};
const icon = n => { const x = el('span', { class: 'icon', 'aria-hidden': 'true' }); x.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">${ICONS[n]}</svg>`; return x };
const withIcon = (n, kind, label, onclick) => el('button', { class: kind + ' iconed', onclick }, icon(n), label);
/* Rename and discard live on the pages of the voice, always together and in the same place. */
const voiceActions = v => [withIcon('pencil', 'bordo', _('Rinomina', 'Rename'), () => renameVoice(v)), withIcon('bin', 'bordo pericolo', _('Scarta voce', 'Discard voice'), () => eliminaVoce(v))];

function regista() {
  const v = voceInScena(), b = brano(v), n = T.voci.length, p = $('#teatro .regista'); protagonista = v.nome;
  const wave = tratto(b.d.segno, { h: 90, suona: b.url, scena: b.scena, etichetta: _('Fai recitare ', 'Make this voice act: ') + bello(v.nome) });
  const go = d => () => { protagonista = T.voci[(T.voci.indexOf(v) + d + n) % n].nome; pezzo = ''; zitto(); regista(); palco.entra(brano(voceInScena()).scena, false, true) };
  document.querySelectorAll('.comparsa').forEach(c => c.setAttribute('aria-pressed', String(c.dataset.v === v.nome)));
  const lines = pezzi(v).filter(([k, d]) => !k || d.lingua === v.lingua || !d.lingua);
  const door = (i, title, about, to) => el('button', { class: 'door', onclick: to }, icon(i), el('span', {}, el('b', {}, title), el('small', {}, about)), icon('next'));
  p.style.setProperty('--v', inchiostro(v.nome));
  metti(p,
    el('div', { class: 'capo' }, el('div', {}, el('h2', { class: 'nome-v' }, bello(v.nome)), el('p', { class: 'aiuto' }, v.descrizione || _('Clonata da una registrazione', 'Cloned from a recording'))),
      n > 1 ? el('div', { class: 'turn' }, el('button', { 'aria-label': _('Voce precedente', 'Previous voice'), onclick: go(-1) }, icon('back')), el('button', { 'aria-label': _('Voce successiva', 'Next voice'), onclick: go(1) }, icon('next'))) : null),
    el('div', { class: 'player' }, el('button', { class: 'play', 'aria-label': _('Ascolta', 'Listen'), title: _('Ascolta', 'Listen'), onclick: () => au.paused ? wave.click() : zitto() }, icon('play'), icon('stop')), wave),
    lines.length > 1 ? el('div', { class: 'moods', role: 'group', 'aria-label': _('Che cosa ascolti', 'What you listen to') }, lines.map(([k, d]) => el('button', { 'aria-pressed': String(k === pezzo), onclick: () => { pezzo = k; zitto(); regista(); $('#teatro .regista .tratto').click(); $('#teatro .moods [aria-pressed=true]')?.focus({ preventScroll: true }) } }, k ? maschera(d.tono) : figura(v.personaggio), el('span', {}, k ? nomeTono(d.tono) : _('Si presenta', 'Introduction'))))) : null,
    el('div', { class: 'doors' },
      door('detail', _('Dettaglio voce', 'Voice details'), _('Toni, prove e voce istantanea', 'Tones, tests and instant voice'), () => vai('voce', v.nome)),
      door('shape', _('Modella voce', 'Shape voice'), _('Timbro, ritmo e recitazione', 'Timbre, pace and acting'), () => vai('shape', v.nome)),
      withIcon('bin', 'discard', _('Scarta voce', 'Discard voice'), () => eliminaVoce(v))));
}

/* While something is playing the round button stops it. */
addEventListener('DOMContentLoaded', () => ['play', 'pause', 'ended', 'emptied'].forEach(e => au.addEventListener(e, () => document.querySelectorAll('.player').forEach(p => p.classList.toggle('on', !au.paused && p.contains(quale))))));
