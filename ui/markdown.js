/* The part of Markdown that release notes use, as elements and never as HTML: titles, lists, paragraphs, bold, italic, code and web links. */
function markdownInline(text) {
  const out = [], sign = /`([^`]+)`|\*\*(.+?)\*\*(?!\*)|\*([^\s*](?:[^*]*[^\s*])?)\*|\[([^\]]+)\]\(([^)\s]+)\)|\\([\\`*_[\]#-])/g; let at = 0, m;
  while ((m = sign.exec(text))) {
    out.push(text.slice(at, m.index)); at = sign.lastIndex;
    out.push(m[1] ? el('code', {}, m[1]) : m[2] ? el('b', {}, ...markdownInline(m[2])) : m[3] ? el('em', {}, ...markdownInline(m[3])) : m[6] ? m[6] : /^https?:\/\//i.test(m[5]) ? el('a', { href: m[5], target: '_blank', rel: 'noopener noreferrer' }, ...markdownInline(m[4])) : el('span', {}, ...markdownInline(m[4])));
  }
  return [...out, text.slice(at)].filter(x => x !== '');
}
function markdown(source) {
  const root = document.createDocumentFragment(), lists = []; let words = null; // the block that the next line may continue
  const close = () => { if (words) { words.node.append(...markdownInline(words.text)); words = null } };
  for (const line of String(source).replace(/\r/g, '').split('\n')) {
    const title = line.match(/^#{1,6}\s+(.+?)\s*#*$/), item = line.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
    if (!line.trim()) { close(); continue }
    if (title) { close(); lists.length = 0; root.append(el('h3', {}, ...markdownInline(title[1]))); continue }
    if (item) {
      close(); const depth = item[1].length, kind = /\d/.test(item[2]) ? 'ol' : 'ul';
      while (lists.length && lists.at(-1).depth > depth) lists.pop();
      if (!lists.length || lists.at(-1).depth < depth) { const node = el(kind, {}); (lists.at(-1)?.node.lastElementChild || root).append(node); lists.push({ depth, node }) }
      const li = el('li', {}); lists.at(-1).node.append(li); words = { node: li, text: item[3] }; continue;
    }
    if (words) { words.text += ' ' + line.trim(); continue }
    if (!/^\s/.test(line)) lists.length = 0;
    const p = el('p', {}); (lists.at(-1)?.node.lastElementChild || root).append(p); words = { node: p, text: line.trim() };
  }
  close(); return root;
}
