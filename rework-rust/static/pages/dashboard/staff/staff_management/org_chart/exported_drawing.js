// The chart as a picture: an SVG drawn from its cards, or a PNG of it.
import { saveFile } from 'kotbo/save-file';

/** The cards of a tree as it is drawn, with their children. */
export function cardsOf(list) {
  return [...list.children].map((branch) => {
    const card = branch.querySelector(':scope > .org-card');
    return {
      title: card.querySelector('h3').textContent,
      subtitle: card.querySelector('.org-card__titles p')?.textContent || card.querySelector('.org-card__lead b')?.textContent || '',
      color: card.dataset.color,
      sections: [...card.querySelectorAll('.org-section')].map((section) => ({
        title: section.querySelector('h4').textContent,
        members: [...section.querySelectorAll('[data-member]')].map((member) => member.dataset.name),
      })),
      children: cardsOf(branch.querySelector(':scope > .org-children') ?? document.createElement('ul')),
    };
  });
}

/* An SVG of its own: the outline exports as the tree. */
const CARD_WIDTH = 248;
const GAP_SIBLING = 28;
const GAP_DEPTH = 44;
const MARGIN = 32;
const HEADER = 50;
const SUBTITLE = 18;
const SECTION_TITLE = 24;
const MEMBER_LINE = 19;
const SECTION_END = 6;
const INK = { background: '#ffffff', card: '#f8f8fa', border: '#d9d9e0', text: '#18181b', muted: '#5f5f6b', link: '#a1a1aa', accent: '#6366f1' };

// A control character from Discord would make the SVG unreadable.
// eslint-disable-next-line no-control-regex
const escaped = (text) => text.replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const fit = (text, most) => {
  const chars = Array.from(text);
  return chars.length > most ? `${chars.slice(0, most - 1).join('')}…` : text;
};
const heightOf = (card) => HEADER + (card.subtitle ? SUBTITLE : 0)
  + card.sections.reduce((sum, section) => sum + SECTION_TITLE + Math.max(1, section.members.length) * MEMBER_LINE + SECTION_END, 0);
function measure(card, horizontal) {
  const children = card.children.map((child) => measure(child, horizontal));
  const height = heightOf(card);
  const span = children.reduce((sum, child) => sum + child.span, 0) + GAP_SIBLING * Math.max(0, children.length - 1);
  return { card, height, children, span: Math.max(horizontal ? height : CARD_WIDTH, span) };
}
function cardSvg(card, height, x, y, noMember) {
  // A color of the page, not one of its own, would be lost in the file.
  const color = escaped(/^#[\da-f]{3,8}$/i.test(card.color) ? card.color : INK.accent);
  const parts = [
    `<rect x="${x}" y="${y}" width="${CARD_WIDTH}" height="${height}" rx="10" fill="${INK.card}" stroke="${INK.border}"/>`,
    `<rect x="${x}" y="${y + 12}" width="3" height="24" rx="1.5" fill="${color}"/>`,
    `<text x="${x + 16}" y="${y + 30}" font-size="15" font-weight="600" fill="${INK.text}">${escaped(fit(card.title, 26))}</text>`,
  ];
  let line = y + HEADER;
  if (card.subtitle) {
    parts.push(`<text x="${x + 16}" y="${line - 4}" font-size="12" fill="${INK.muted}">${escaped(fit(card.subtitle, 36))}</text>`);
    line += SUBTITLE;
  }
  for (const section of card.sections) {
    parts.push(`<text x="${x + 16}" y="${line + 14}" font-size="12" font-weight="600" fill="${INK.muted}">${escaped(fit(section.title, 30))} (${section.members.length})</text>`);
    line += SECTION_TITLE;
    for (const member of section.members) {
      parts.push(`<text x="${x + 16}" y="${line + 12}" font-size="13" fill="${INK.text}">${escaped(fit(member, 32))}</text>`);
      line += MEMBER_LINE;
    }
    if (!section.members.length) {
      parts.push(`<text x="${x + 16}" y="${line + 12}" font-size="12" fill="${INK.muted}">${escaped(noMember)}</text>`);
      line += MEMBER_LINE;
    }
    line += SECTION_END;
  }
  return parts.join('');
}
export function drawing(cards, layout, noMember) {
  const horizontal = layout === 'horizontal';
  const out = [];
  let right = 0;
  let bottom = 0;
  // `cross` runs between siblings, `depth` from a level to the next. Gives where the card is linked.
  const place = (box, cross, depth) => {
    const size = horizontal ? box.height : CARD_WIDTH;
    const center = cross + box.span / 2;
    const x = horizontal ? depth : center - size / 2;
    const y = horizontal ? center - size / 2 : depth;
    out.push(cardSvg(box.card, box.height, x, y, noMember));
    right = Math.max(right, x + CARD_WIDTH);
    bottom = Math.max(bottom, y + box.height);
    const fromX = horizontal ? x + CARD_WIDTH : center;
    const fromY = horizontal ? center : y + box.height;
    const next = (horizontal ? x + CARD_WIDTH : y + box.height) + GAP_DEPTH;
    const span = box.children.reduce((sum, child) => sum + child.span, 0) + GAP_SIBLING * Math.max(0, box.children.length - 1);
    let cursor = cross + (box.span - span) / 2;
    for (const child of box.children) {
      const to = place(child, cursor, next);
      const middle = next - GAP_DEPTH / 2;
      const path = horizontal ? `M${fromX} ${fromY}H${middle}V${to.y}H${to.x}` : `M${fromX} ${fromY}V${middle}H${to.x}V${to.y}`;
      out.push(`<path d="${path}" fill="none" stroke="${INK.link}"/>`);
      cursor += child.span + GAP_SIBLING;
    }
    return horizontal ? { x, y: center } : { x: center, y };
  };
  let cursor = MARGIN;
  for (const card of cards) {
    const box = measure(card, horizontal);
    place(box, cursor, MARGIN);
    cursor += box.span + GAP_SIBLING;
  }
  const width = Math.ceil(right + MARGIN);
  const height = Math.ceil(bottom + MARGIN);
  const source = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="system-ui, -apple-system, 'Segoe UI', sans-serif"><rect width="${width}" height="${height}" fill="${INK.background}"/>${out.join('')}</svg>`;
  return { source, width, height };
}

export const safeName = (name) => name.replace(/[^\p{L}\p{N} _-]+/gu, '').trim() || 'organigramme';
/** At twice the size to stay sharp once shared, smaller if a canvas couldn't hold it. */
export async function savePng({ source, width, height }, file) {
  const image = new Image();
  await new Promise((resolve, reject) => {
    image.onload = resolve;
    image.onerror = reject;
    // In `data:`: the page's rules refuse `blob:`.
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(source)}`;
  });
  const scale = Math.min(2, 16000 / Math.max(width, height));
  const canvas = Object.assign(document.createElement('canvas'), { width: Math.ceil(width * scale), height: Math.ceil(height * scale) });
  const context = canvas.getContext('2d');
  context.scale(scale, scale);
  context.drawImage(image, 0, 0);
  const blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('png');
  saveFile(`${safeName(file)}.png`, blob);
}
