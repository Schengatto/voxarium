/* Words that are written alike and said in two ways: under the text being written, one tap says which one is meant. */
const plainWords = t => (t || '').replace(/([\p{L}\p{M}\d])\{[^{}]+\}/gu, '$1').replace(/\{[A-Z0-9 ]*[012][A-Z0-9 ]*\}/g, '');
const wordHints = (area, language) => {
  const box = el('div', { class: 'doubts', role: 'status', hidden: true }); let wait, last = '';
  const look = async () => {
    const l = language(), t = area.value; if (l !== 'it' && l !== 'en') { box.hidden = true; return } if (last === l + t) return; last = l + t;
    const found = t.trim() ? await api('doubts', { text: t, language: l }).catch(() => []) : []; if (area.value !== t) return;
    box.hidden = !found.length;
    metti(box, found.slice(0, 4).map(d => el('div', {}, el('span', {}, _('Come si legge ', 'How is '), el('b', {}, '«' + d.word + '»'), _('?', ' said?')), d.options.map(o => el('button', { type: 'button', onmousedown: e => e.preventDefault(), onclick: () => {
      const c = [...area.value]; c.splice(d.at, [...d.word].length, o.write); area.value = c.join(''); area.dispatchEvent(new Event('input', { bubbles: true })); look() } }, el('b', {}, l === 'it' ? o.write : o.en), l === 'it' ? ' ' + _(o.it, o.en) : '')))));
  };
  area.addEventListener('input', () => { clearTimeout(wait); wait = setTimeout(look, 350) }); setTimeout(look, 50); return box;
};
