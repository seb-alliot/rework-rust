// What is read in a document: its text, its titles, its modules.
import { isSiteModuleKey } from '../modules.js';

export function foldSearchText(value) {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/\s+/g, ' ')
    .trim();
}
export function extractSiteDocumentText(doc, maxLength = 200_000) {
  const parts = [];
  let length = 0;
  const visit = (node) => {
    if (length >= maxLength)
      return;
    if (node.type === 'text' && node.text) {
      parts.push(node.text);
      length += node.text.length;
      return;
    }
    if (node.type === 'faqItem' && typeof node.attrs?.question === 'string') {
      parts.push(` ${node.attrs.question} `);
    }
    if (node.type === 'image' && typeof node.attrs?.caption === 'string' && node.attrs.caption) {
      parts.push(` ${node.attrs.caption} `);
    }
    for (const child of node.content ?? [])
      visit(child);
    if (node.type !== 'text' && node.type !== 'hardBreak')
      parts.push(' ');
  };
  for (const node of doc.content)
    visit(node);
  return parts.join('').replace(/\s+/g, ' ').trim().slice(0, maxLength);
}
export function headingAnchor(text) {
  const base = foldSearchText(text)
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 80);
  return base || 'section';
}
export function collectSiteHeadings(doc) {
  const headings = [];
  const used = new Map();
  const visit = (node) => {
    if (node.type === 'heading') {
      const text = (node.content ?? []).map((n) => n.text ?? '').join('').trim();
      if (text) {
        const base = headingAnchor(text);
        const count = used.get(base) ?? 0;
        used.set(base, count + 1);
        headings.push({ level: Number(node.attrs?.level ?? 2), text, id: count === 0 ? base : `${base}-${count + 1}` });
      }
      return;
    }
    for (const child of node.content ?? [])
      visit(child);
  };
  for (const node of doc.content)
    visit(node);
  return headings;
}
export function collectSiteModules(doc) {
  const found = new Set();
  const visit = (node) => {
    if (node.type === 'module' && isSiteModuleKey(node.attrs?.module))
      found.add(node.attrs.module);
    for (const child of node.content ?? [])
      visit(child);
  };
  for (const node of doc.content)
    visit(node);
  return [...found];
}
export function estimateReadingMinutes(text) {
  const words = text.split(/\s+/).filter(Boolean).length;
  return Math.max(1, Math.round(words / 220));
}
