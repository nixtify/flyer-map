// What the design manifest forbids (docs/MANIFEST-DESIGN.md, §8), looked for in the page a browser shows: for design-check.mjs, and for the flows that
// reach views the try-out does not have.

// The rules, run in the page on what is visible now, all of it or only what is `within` a selector. Answers one line per breach.
export function audit(within) {
  const out = [];
  const seen = (el) => { if (within && !el.closest(within)) return false; if (el.closest('.dialog:not(.open), [inert], .sheet:not(.open)')) return false; if (el.checkVisibility && !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) return false; const r = el.getBoundingClientRect(); const s = getComputedStyle(el); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.05 && r.bottom > 0 && r.top < innerHeight; };
  const name = (el) => `${el.tagName.toLowerCase()}${el.className && typeof el.className === 'string' ? '.' + el.className.trim().split(/\s+/).slice(0, 3).join('.') : ''}${el.getAttribute('aria-label') ? `[${el.getAttribute('aria-label')}]` : ''}`;
  const controls = 'button, [role="radio"], [role="tab"], [role="switch"], a[href], input:not([type="hidden"]), select, label.accent-swatch';
  // §1.3: nothing runs out of the screen sideways
  if (document.scrollingElement.scrollWidth > innerWidth + 1) out.push(`page wider than the screen (${document.scrollingElement.scrollWidth} > ${innerWidth})`);
  for (const el of document.querySelectorAll('.sheet.open, .sheet.open .sheet-body, .page, .page .studio-body, .dialog.open, .panel')) {
    if (seen(el) && el.scrollWidth > el.clientWidth + 1) out.push(`${name(el)} wider than itself (${el.scrollWidth} > ${el.clientWidth})`);
  }
  // §1.1, §1.2: a row of controls never wraps
  for (const el of document.querySelectorAll('body *')) {
    if (!seen(el)) continue;
    const s = getComputedStyle(el);
    if (s.display.includes('flex') && s.flexWrap === 'wrap' && el.querySelector(controls)) {
      const kids = [...el.children].filter(seen);
      const tops = new Set(kids.map((k) => Math.round(k.getBoundingClientRect().top)));
      out.push(`${name(el)} may wrap its controls (flex-wrap: wrap${tops.size > 1 ? `, wraps now into ${tops.size} rows` : ''})`);
    }
  }
  for (const el of document.querySelectorAll('[data-row]')) {
    if (!seen(el)) continue;
    const tops = new Set([...el.children].filter(seen).map((k) => Math.round(k.getBoundingClientRect().top)));
    if (tops.size > 1) out.push(`${name(el)} is one row but breaks into ${tops.size}`);
  }
  // §2.5: chips only up to four in a group
  for (const el of document.querySelectorAll('.chips')) {
    if (!seen(el)) continue;
    const n = [...el.querySelectorAll(':scope > .chip, :scope > * > .chip')].filter(seen).length;
    if (n > 4 && !el.matches('[data-strip]')) out.push(`${name(el)} has ${n} chips (a list from five on)`);
  }
  // §2.1: the rows of one list are equally high, kind by kind
  for (const list of document.querySelectorAll('ul.list')) {
    if (!seen(list)) continue;
    const by = new Map();
    for (const li of list.querySelectorAll(':scope > li, :scope > li > .list-item')) {
      const row = li.matches('.list-item') ? li : li.querySelector(':scope > .list-item') ?? li;
      if (!seen(row) || row !== li && li.matches('li') && li.querySelector(':scope > .list-item')) { if (row === li) continue; }
      const kind = `${row.classList.contains('two') ? 'two' : 'one'}`;
      const h = Math.round(row.getBoundingClientRect().height);
      by.set(kind, [...(by.get(kind) ?? []), h]);
    }
    for (const [kind, hs] of by) if (Math.max(...hs) - Math.min(...hs) > 2) out.push(`${name(list)}: rows of the same kind (${kind}) are ${Math.min(...hs)} to ${Math.max(...hs)} px high`);
  }
  // §5.3, §5.4: readable, and big enough for a thumb
  for (const el of document.querySelectorAll(controls)) {
    if (!seen(el) || el.closest('.maplibregl-ctrl, .diag-log, [aria-hidden="true"]') || el.matches('input[type="color"]')) continue;
    // a field is tapped on its whole box (the search bar), not on its line of text
    const r = (el.matches('input, select') ? el.closest('.searchbar, .field, .select-field, label') ?? el : el).getBoundingClientRect();
    if (Math.min(r.width, r.height) < 39.5) out.push(`${name(el)} is ${Math.round(r.width)}×${Math.round(r.height)} px (too small to tap)`);
  }
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const small = new Set();
  const mono = new Set();
  while (walker.nextNode()) {
    const t = walker.currentNode;
    const el = t.parentElement;
    if (!t.textContent.trim() || !el || !seen(el) || el.closest('.maplibregl-ctrl, .crash-card')) continue;
    const s = getComputedStyle(el);
    if (parseFloat(s.fontSize) < 12) small.add(`${name(el)} (${s.fontSize})`);
    if (/mono|courier|consolas/i.test(s.fontFamily) && !el.closest('.code-text, code, pre')) mono.add(name(el));
  }
  for (const x of small) out.push(`text smaller than 12 px: ${x}`);
  for (const x of mono) out.push(`fixed-width font for UI text: ${x}`);
  // §4.2: no sentences right under a heading
  // (a question before what cannot be taken back is allowed: dialogs are left out)
  for (const h of document.querySelectorAll('.sheet.open h3, .page h3, .sheet.open h2 + p, .page h2 + p')) {
    const next = h.matches('p') ? h : h.nextElementSibling;
    if (next && next.matches('p') && seen(next) && /[a-zäöü]{3,}\. [A-ZÄÖÜ]|[a-zäöü]{3,}\.$/.test(next.textContent.trim())) out.push(`a sentence under a heading: "${next.textContent.trim().slice(0, 60)}"`);
  }
  return out;
}
