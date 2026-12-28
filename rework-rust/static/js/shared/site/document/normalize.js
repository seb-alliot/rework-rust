// A document brought back to what the server accepts.
import { normalizeModuleConfig, isSiteModuleKey } from '../modules.js';
import { SITE_DOCUMENT_LIMITS, SITE_TEXT_ALIGNS, SITE_CALLOUT_VARIANTS, SITE_BUTTON_VARIANTS, SITE_HIGHLIGHT_COLORS, SITE_VIDEO_PROVIDERS, SITE_IMAGE_WIDTHS, SITE_BANNER_TONES, SITE_GALLERY_LAYOUTS, SITE_SECTION_LIMITS, SITE_SECTION_LAYOUTS, SITE_SECTION_BACKGROUNDS, SITE_SECTION_GRADIENTS, SITE_SECTION_PADDINGS, SITE_SECTION_WIDTHS, SITE_SECTION_HEIGHTS, SITE_SECTION_ALIGNS, SITE_SECTION_ANIMATIONS, SITE_SECTION_VISIBILITY, SITE_SECTION_MAX_COLUMNS, SITE_SECTION_DEFAULTS } from './choices.js';
import { isRecord, str, oneOf, int, safeParse } from './values.js';
import { sectionLayoutFor } from './sections.js';
import { sanitizeSiteHref, sanitizeSiteImageSrc, isValidVideoId } from './addresses.js';

const BLOCK_CONTENT = {
  paragraph: 'inline',
  heading: 'inline',
  blockquote: 'block',
  codeBlock: 'inline',
  bulletList: ['listItem'],
  orderedList: ['listItem'],
  listItem: 'block',
  taskList: ['taskItem'],
  taskItem: 'block',
  horizontalRule: 'none',
  image: 'none',
  table: ['tableRow'],
  tableRow: ['tableHeader', 'tableCell'],
  tableHeader: 'block',
  tableCell: 'block',
  callout: 'block',
  grid: ['gridCell'],
  gridCell: 'block',
  button: 'none',
  faq: ['faqItem'],
  faqItem: 'block',
  video: 'none',
  toc: 'none',
  module: 'none',
  banner: 'block',
  gallery: 'none',
  testimonials: ['testimonial'],
  testimonial: 'block',
  section: ['column'],
  column: 'block',
};
const TOP_BLOCKS = new Set(Object.keys(BLOCK_CONTENT).filter((type) => !['listItem', 'taskItem', 'tableRow', 'tableHeader', 'tableCell', 'gridCell', 'faqItem', 'testimonial', 'section', 'column'].includes(type)));
const INLINE_NODES = new Set(['text', 'hardBreak']);
const MARK_TYPES = new Set(['bold', 'italic', 'underline', 'strike', 'code', 'link', 'highlight', 'subscript', 'superscript']);
function normalizeMarks(marks) {
  if (!Array.isArray(marks))
    return undefined;
  const out = [];
  const seen = new Set();
  for (const mark of marks) {
    if (!isRecord(mark) || typeof mark.type !== 'string')
      continue;
    const type = mark.type;
    if (!MARK_TYPES.has(type) || seen.has(type))
      continue;
    const attrs = isRecord(mark.attrs) ? mark.attrs : {};
    if (type === 'link') {
      const href = sanitizeSiteHref(attrs.href);
      if (!href)
        continue;
      out.push({ type, attrs: { href } });
    }
    else if (type === 'highlight') {
      out.push({ type, attrs: { color: oneOf(attrs.color, SITE_HIGHLIGHT_COLORS, 'accent') } });
    }
    else {
      out.push({ type });
    }
    seen.add(type);
  }
  return out.length > 0 ? out : undefined;
}
function normalizeAttrs(type, attrs) {
  switch (type) {
    case 'paragraph':
      return attrs.textAlign && attrs.textAlign !== 'left' ? { textAlign: oneOf(attrs.textAlign, SITE_TEXT_ALIGNS, 'left') } : undefined;
    case 'heading':
      return {
        level: int(attrs.level, 1, 4, 2),
        ...(attrs.textAlign && attrs.textAlign !== 'left' ? { textAlign: oneOf(attrs.textAlign, SITE_TEXT_ALIGNS, 'left') } : {}),
      };
    case 'orderedList':
      return { start: int(attrs.start, 1, 100_000, 1) };
    case 'taskItem':
      return { checked: attrs.checked === true };
    case 'codeBlock': {
      const language = str(attrs.language, 30).toLowerCase();
      return /^[a-z0-9+#-]{1,30}$/.test(language) ? { language } : undefined;
    }
    case 'tableHeader':
    case 'tableCell':
      return { colspan: int(attrs.colspan, 1, SITE_DOCUMENT_LIMITS.maxTableColumns, 1), rowspan: int(attrs.rowspan, 1, 50, 1) };
    case 'image': {
      const src = sanitizeSiteImageSrc(attrs.src);
      if (!src)
        return null;
      return {
        src,
        alt: str(attrs.alt, 300),
        caption: str(attrs.caption, 300),
        width: oneOf(attrs.width, SITE_IMAGE_WIDTHS, 'wide'),
      };
    }
    case 'callout':
      return { variant: oneOf(attrs.variant, SITE_CALLOUT_VARIANTS, 'info'), icon: str(attrs.icon, 16) };
    case 'grid':
      return { columns: int(attrs.columns, 1, 4, 2) };
    case 'gridCell':
      return { span: int(attrs.span, 1, 4, 1), rowSpan: int(attrs.rowSpan, 1, 3, 1), surface: attrs.surface === false ? false : true };
    case 'button': {
      const href = sanitizeSiteHref(attrs.href);
      const label = str(attrs.label, 80).trim();
      if (!href || !label)
        return null;
      return { label, href, variant: oneOf(attrs.variant, SITE_BUTTON_VARIANTS, 'primary'), align: oneOf(attrs.align, SITE_TEXT_ALIGNS, 'left') };
    }
    case 'faqItem': {
      const question = str(attrs.question, 300).trim();
      return { question: question || '…', open: attrs.open === true };
    }
    case 'video': {
      const provider = oneOf(attrs.provider, SITE_VIDEO_PROVIDERS, 'youtube');
      const videoId = str(attrs.videoId, 40);
      if (!isValidVideoId(provider, videoId))
        return null;
      return { provider, videoId, caption: str(attrs.caption, 300) };
    }
    case 'toc':
      return { maxLevel: int(attrs.maxLevel, 2, 4, 3) };
    case 'banner':
      return {
        image: sanitizeSiteImageSrc(attrs.image) ?? '',
        tone: oneOf(attrs.tone, SITE_BANNER_TONES, 'surface'),
        align: oneOf(attrs.align, ['left', 'center'], 'center'),
        tall: attrs.tall === true,
      };
    case 'gallery': {
      const images = (Array.isArray(attrs.images) ? attrs.images : [])
        .filter(isRecord)
        .map((image) => ({ src: sanitizeSiteImageSrc(image.src) ?? '', alt: str(image.alt, 300), caption: str(image.caption, 300) }))
        .filter((image) => image.src)
        .slice(0, SITE_SECTION_LIMITS.galleryImages);
      return { images, layout: oneOf(attrs.layout, SITE_GALLERY_LAYOUTS, 'grid'), columns: int(attrs.columns, 2, 4, 3) };
    }
    case 'testimonials':
      return { columns: int(attrs.columns, 1, 3, 3) };
    case 'testimonial':
      return { name: str(attrs.name, 80).trim(), role: str(attrs.role, 80).trim(), avatar: sanitizeSiteImageSrc(attrs.avatar) ?? '' };
    case 'section': {
      const bgColor = typeof attrs.bgColor === 'string' && /^#[0-9a-f]{6}$/i.test(attrs.bgColor) ? attrs.bgColor.toLowerCase() : '';
      const bgImage = sanitizeSiteImageSrc(attrs.bgImage) ?? '';
      const background = oneOf(attrs.background, SITE_SECTION_BACKGROUNDS, 'none');
      const anchor = str(attrs.anchor, 60).trim().toLowerCase();
      return {
        layout: oneOf(attrs.layout, SITE_SECTION_LAYOUTS, '1'),
        background: (background === 'color' && !bgColor) || (background === 'image' && !bgImage) ? 'none' : background,
        bgColor,
        bgImage,
        bgGradient: oneOf(attrs.bgGradient, SITE_SECTION_GRADIENTS, 'accent'),
        overlay: int(attrs.overlay, 0, 80, SITE_SECTION_DEFAULTS.overlay),
        padding: oneOf(attrs.padding, SITE_SECTION_PADDINGS, 'medium'),
        width: oneOf(attrs.width, SITE_SECTION_WIDTHS, 'contained'),
        height: oneOf(attrs.height, SITE_SECTION_HEIGHTS, 'auto'),
        align: oneOf(attrs.align, SITE_SECTION_ALIGNS, 'top'),
        animation: oneOf(attrs.animation, SITE_SECTION_ANIMATIONS, 'none'),
        visibleOn: oneOf(attrs.visibleOn, SITE_SECTION_VISIBILITY, 'all'),
        anchor: /^[a-z0-9][a-z0-9-]{0,59}$/.test(anchor) ? anchor : '',
      };
    }
    case 'module': {
      if (!isSiteModuleKey(attrs.module))
        return null;
      const moduleKey = attrs.module;
      return { module: moduleKey, config: normalizeModuleConfig(moduleKey, attrs.config) };
    }
    default:
      return undefined;
  }
}
function normalizeInline(raw, state) {
  const out = [];
  for (const child of raw) {
    if (state.nodes >= SITE_DOCUMENT_LIMITS.maxNodes)
      break;
    if (!isRecord(child) || typeof child.type !== 'string' || !INLINE_NODES.has(child.type))
      continue;
    state.nodes += 1;
    if (child.type === 'hardBreak') {
      out.push({ type: 'hardBreak' });
      continue;
    }
    const text = str(child.text, SITE_DOCUMENT_LIMITS.maxTextLength);
    if (!text)
      continue;
    const marks = normalizeMarks(child.marks);
    const previous = out[out.length - 1];
    if (previous?.type === 'text' && JSON.stringify(previous.marks ?? null) === JSON.stringify(marks ?? null)) {
      previous.text = `${previous.text ?? ''}${text}`.slice(0, SITE_DOCUMENT_LIMITS.maxTextLength);
      continue;
    }
    out.push(marks ? { type: 'text', text, marks } : { type: 'text', text });
  }
  return out;
}
function normalizeBlock(raw, allowed, depth, state) {
  if (state.nodes >= SITE_DOCUMENT_LIMITS.maxNodes || depth > SITE_DOCUMENT_LIMITS.maxDepth)
    return null;
  if (!isRecord(raw) || typeof raw.type !== 'string')
    return null;
  const type = raw.type;
  const rule = BLOCK_CONTENT[type];
  if (!rule)
    return null;
  if (allowed === 'block' ? !TOP_BLOCKS.has(type) : Array.isArray(allowed) ? !allowed.includes(type) : true)
    return null;
  const attrs = normalizeAttrs(type, isRecord(raw.attrs) ? raw.attrs : {});
  if (attrs === null)
    return null;
  state.nodes += 1;
  const node = { type };
  if (attrs)
    node.attrs = attrs;
  const children = Array.isArray(raw.content) ? raw.content : [];
  if (rule === 'inline') {
    let inline = normalizeInline(children, state);
    if (type === 'codeBlock')
      inline = inline.filter((n) => n.type === 'text').map((n) => ({ type: 'text', text: n.text }));
    if (inline.length > 0)
      node.content = inline;
  }
  else if (rule !== 'none') {
    const content = [];
    for (const child of children) {
      const normalized = normalizeBlock(child, rule, depth + 1, state);
      if (normalized)
        content.push(normalized);
    }
    if (content.length === 0) {
      if (['bulletList', 'orderedList', 'taskList', 'table', 'tableRow', 'grid', 'faq', 'testimonials'].includes(type))
        return null;
      content.push(type === 'section' ? { type: 'column', content: [{ type: 'paragraph' }] } : { type: 'paragraph' });
    }
    node.content = content;
  }
  if (type === 'section' && node.attrs && node.content) {
    node.content = node.content.slice(0, SITE_SECTION_MAX_COLUMNS);
    if (String(node.attrs.layout).split('-').length !== node.content.length)
      node.attrs.layout = sectionLayoutFor(node.content.length);
  }
  if (type === 'table') {
    for (const row of node.content ?? []) {
      if (row.content && row.content.length > SITE_DOCUMENT_LIMITS.maxTableColumns) {
        row.content = row.content.slice(0, SITE_DOCUMENT_LIMITS.maxTableColumns);
      }
    }
  }
  return node;
}
export function normalizeSiteDocument(input) {
  const raw = typeof input === 'string' ? safeParse(input) : input;
  if (!isRecord(raw) || raw.type !== 'doc' || !Array.isArray(raw.content))
    return { type: 'doc', content: [] };
  const state = { nodes: 0 };
  const content = [];
  for (const child of raw.content) {
    const node = normalizeBlock(child, isRecord(child) && child.type === 'section' ? ['section'] : 'block', 1, state);
    if (node)
      content.push(node);
  }
  return { type: 'doc', content };
}
