/* Directions for the actor, as labels with suggestions. The model understands English best, so each suggestion carries its English words;
   whatever the user types is kept as it is. The value stays one line of text, with commas. */
const DIRECTIONS = () => [
  [_('Ritmo', 'Pace'), [['lento', 'slow'], ['veloce', 'fast'], ['con lunghe pause', 'with long pauses'], ['senza fretta', 'unhurried'], ['tutto d’un fiato', 'all in one breath'], ['esitante', 'hesitant']]],
  [_('Forza', 'Strength'), [['a bassa voce', 'in a low voice'], ['a voce alta', 'loudly'], ['gridando', 'shouting'], ['senza fiato', 'out of breath'], ['con energia', 'energetic'], ['con un filo di voce', 'barely audible']]],
  [_('Stato d’animo', 'Mood'), [['stanco', 'tired'], ['divertito', 'amused'], ['nervoso', 'nervous'], ['sorpreso', 'surprised'], ['orgoglioso', 'proud'], ['imbarazzato', 'embarrassed'], ['sospettoso', 'suspicious'], ['sollevato', 'relieved'], ['geloso', 'jealous'], ['quasi in lacrime', 'on the verge of tears'], ['deluso', 'disappointed'], ['innamorato', 'in love']]],
  [_('Modo di fare', 'Manner'), [['sorridendo', 'smiling'], ['ridendo', 'laughing'], ['gentile', 'gentle'], ['sarcastico', 'sarcastic'], ['minaccioso', 'threatening'], ['misterioso', 'mysterious'], ['autorevole', 'authoritative'], ['seducente', 'seductive'], ['infantile', 'childlike'], ['assonnato', 'sleepy']]],
  [_('Come se…', 'As if…'), [['raccontasse un segreto', 'as if telling a secret'], ['parlasse a un bambino', 'as if talking to a small child'], ['leggesse una favola', 'as if reading a bedtime story'], ['facesse la radiocronaca', 'like a sports commentator'], ['fosse alla radio', 'like a radio host'], ['desse un ordine', 'as if giving an order'], ['parlasse da solo', 'as if thinking aloud'], ['chiedesse scusa', 'as if apologizing']]]];
const splitDirections = v => (v || '').split(',').map(x => x.trim()).filter(Boolean);
/* What a label shows: the user's language for a known suggestion, the words themselves otherwise. */
const directionName = en => { const f = !EN && DIRECTIONS().flatMap(g => g[1]).find(x => x[1] === en.toLowerCase()); return f ? f[0] : en };

let nDirections = 0;
function directionField(value, changed, max = 200) {
  const id = 'dir' + ++nDirections, chosen = splitDirections(value); let at = -1, options = [];
  const input = el('input', { role: 'combobox', autocomplete: 'off', 'aria-expanded': 'false', 'aria-controls': id, 'aria-autocomplete': 'list', 'aria-label': _('Aggiungi un’indicazione', 'Add a direction') });
  const list = el('div', { class: 'dirlist', id, role: 'listbox', 'aria-multiselectable': 'true', hidden: true }), labels = el('div', { class: 'dirlabels' }), box = el('div', { class: 'directions' }, labels, list);
  const has = en => chosen.some(x => x.toLowerCase() === en.toLowerCase()), tell = () => changed(chosen.join(', '));
  const show = () => { labels.replaceChildren(...chosen.map((x, i) => el('span', { class: 'dir' }, directionName(x), el('button', { type: 'button', 'aria-label': _('Togli ', 'Remove ') + directionName(x), onclick: () => { chosen.splice(i, 1); tell(); show(); input.focus() } }, '×'))), input); input.placeholder = chosen.length ? _('Aggiungi', 'Add') : _('Scegli o scrivi, per esempio: stanco, sorridendo', 'Choose or type, for example: tired, smiling') };
  const close = () => { list.hidden = true; at = -1; input.setAttribute('aria-expanded', 'false'); input.removeAttribute('aria-activedescendant') };
  const toggle = en => { const i = chosen.findIndex(x => x.toLowerCase() === en.toLowerCase()); if (i >= 0) chosen.splice(i, 1); else if ([...chosen, en].join(', ').length <= max) chosen.push(en); else return avvisa(_('Bastano poche indicazioni: togline una per aggiungerne altre.', 'A few directions are enough: remove one to add another.')); input.value = ''; tell(); show(); input.focus(); open() };
  const mark = () => { options.forEach((o, i) => o.classList.toggle('at', i === at)); if (at >= 0) { input.setAttribute('aria-activedescendant', options[at].id); options[at].scrollIntoView({ block: 'nearest' }) } else input.removeAttribute('aria-activedescendant') };
  const open = () => {
    const q = input.value.trim().toLowerCase(), groups = DIRECTIONS().map(([g, l]) => [g, l.filter(([it, en]) => !q || it.toLowerCase().includes(q) || en.includes(q))]).filter(g => g[1].length); options = [];
    const option = (en, text) => { const o = el('button', { type: 'button', role: 'option', tabindex: -1, id: `${id}-${options.length}`, 'aria-selected': String(has(en)), onmousedown: e => e.preventDefault(), onclick: () => toggle(en) }, text); options.push(o); return o };
    const known = groups.some(g => g[1].some(([it, en]) => it.toLowerCase() === q || en === q));
    list.replaceChildren(...groups.map(([g, l]) => el('div', { role: 'group', 'aria-label': g }, el('b', { 'aria-hidden': 'true' }, g), el('div', {}, l.map(([it, en]) => option(en, _(it, en)))))), ...(q && !known ? [el('div', {}, option(input.value.replaceAll(',', ' ').trim(), _(`Usa «${input.value.trim()}»`, `Use “${input.value.trim()}”`)))] : []));
    list.hidden = false; input.setAttribute('aria-expanded', 'true'); at = q ? 0 : -1; mark();
  };
  input.onfocus = () => { open(); list.scrollIntoView({ block: 'nearest', behavior: 'smooth' }) }; input.onclick = open; input.oninput = () => { if (input.value.includes(',')) { const t = input.value.replaceAll(',', ' ').trim(); if (t) return toggle(match(t)); input.value = '' } open() };
  const match = t => DIRECTIONS().flatMap(g => g[1]).find(x => [x[0], x[1]].some(y => y.toLowerCase() === t.toLowerCase()))?.[1] || t;
  input.onblur = () => { const t = input.value.trim(); if (t) { input.value = ''; const x = match(t); if (!has(x)) { chosen.push(x); tell(); show() } } close() };
  input.onkeydown = e => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); if (list.hidden) return open(); at = (at + (e.key === 'ArrowDown' ? 1 : at < 0 ? 0 : -1) + options.length) % options.length; mark() }
    else if (e.key === 'Enter') { e.preventDefault(); if (at >= 0 && !list.hidden) options[at].click(); else if (input.value.trim()) toggle(match(input.value.trim())) }
    else if (e.key === 'Escape' && !list.hidden) { e.preventDefault(); e.stopPropagation(); close() }
    else if (e.key === 'Backspace' && !input.value && chosen.length) { chosen.pop(); tell(); show(); input.focus() }
  };
  labels.onclick = e => { if (e.target === labels) input.focus() };
  show(); return box;
}

/* New lines start from the sample of the voice; from the recording of the tone only where this is on. */
const guideSwitch = (v, t) => { const c = el('input', { type: 'checkbox', checked: !!v.guided?.includes(t), onchange: prova(async () => { try { await api('guide_tone', { voce: v.nome, tono: t, on: c.checked }); T = await api('tutto') } catch (e) { c.checked = !c.checked; throw e } }) });
  return el('label', { class: 'spunta guide', title: _('Le nuove battute imitano questa registrazione invece del campione della voce: il tono si ripete più uguale, ma la voce somiglia meno', 'New lines follow this recording instead of the sample of the voice: the tone repeats more closely, but the voice is less alike') }, c, _('Modello per questo tono', 'Model for this tone')) };
