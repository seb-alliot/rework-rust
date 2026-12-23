// A site page's document: its limits, what a section may be, and the checks the
// server applies to it (`packages/shared/src/site/document.ts`, types removed).
import { normalizeModuleConfig, isSiteModuleKey } from './modules.js';
export const EMPTY_SITE_DOCUMENT = { type: 'doc', content: [] };
export const SITE_DOCUMENT_LIMITS = {
  maxNodes: 6000,
  maxDepth: 16,
  maxTextLength: 20_000,
  maxAttrLength: 2000,
  maxTableColumns: 12,
};
export const SITE_TEXT_ALIGNS = ['left', 'center', 'right', 'justify'];
export const SITE_CALLOUT_VARIANTS = ['info', 'success', 'warning', 'danger', 'note'];
export const SITE_BUTTON_VARIANTS = ['primary', 'secondary', 'ghost'];
export const SITE_HIGHLIGHT_COLORS = ['accent', 'yellow', 'green', 'blue', 'pink', 'red'];
export const SITE_VIDEO_PROVIDERS = ['youtube', 'twitch', 'vimeo'];
export const SITE_IMAGE_WIDTHS = ['small', 'medium', 'wide', 'full'];
export const SITE_BANNER_TONES = ['surface', 'accent', 'dark'];
export const SITE_GALLERY_LAYOUTS = ['grid', 'carousel'];
export const SITE_SECTION_LIMITS = { galleryImages: 24 };
export const SITE_SECTION_LAYOUTS = ['1', '1-1', '2-1', '1-2', '1-1-1', '1-2-1', '1-1-1-1'];
export const SITE_SECTION_BACKGROUNDS = ['none', 'surface', 'accent', 'dark', 'color', 'image', 'gradient'];
export const SITE_SECTION_GRADIENTS = ['accent', 'sunset', 'ocean', 'forest', 'night', 'aurora'];
export const SITE_SECTION_PADDINGS = ['none', 'small', 'medium', 'large'];
export const SITE_SECTION_WIDTHS = ['contained', 'full', 'edge'];
export const SITE_SECTION_HEIGHTS = ['auto', 'tall', 'screen'];
export const SITE_SECTION_ALIGNS = ['top', 'center', 'bottom'];
export const SITE_SECTION_ANIMATIONS = ['none', 'fade', 'slide-up', 'zoom'];
export const SITE_SECTION_VISIBILITY = ['all', 'desktop', 'mobile'];
export const SITE_SECTION_MAX_COLUMNS = 4;
export const SITE_SECTION_DEFAULTS = {
  layout: '1',
  background: 'none',
  bgColor: '',
  bgImage: '',
  bgGradient: 'accent',
  overlay: 45,
  padding: 'medium',
  width: 'contained',
  height: 'auto',
  align: 'top',
  animation: 'none',
  visibleOn: 'all',
  anchor: '',
};
const SAFE_CSS_IMAGE = /^(https:\/\/|\/s\/_\/a\/)[^"'()\s\\]+$/;
export function isDarkSiteColor(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.4;
}
export function siteSectionPresentation(attrs) {
  const a = attrs ?? {};
  const pick = (value, allowed, fallback) => oneOf(value, allowed, fallback);
  const color = a.background === 'color' && typeof a.bgColor === 'string' && /^#[0-9a-f]{6}$/i.test(a.bgColor) ? a.bgColor : '';
  const image = a.background === 'image' && typeof a.bgImage === 'string' && SAFE_CSS_IMAGE.test(a.bgImage) ? a.bgImage : '';
  const requested = pick(a.background, SITE_SECTION_BACKGROUNDS, 'none');
  const background = (requested === 'color' && !color) || (requested === 'image' && !image) ? 'none' : requested;
  const inverse = background === 'dark' || background === 'gradient' || background === 'image' || (color !== '' && isDarkSiteColor(color));
  const height = pick(a.height, SITE_SECTION_HEIGHTS, 'auto');
  const align = pick(a.align, SITE_SECTION_ALIGNS, 'top');
  const visibleOn = pick(a.visibleOn, SITE_SECTION_VISIBILITY, 'all');
  const animation = pick(a.animation, SITE_SECTION_ANIMATIONS, 'none');
  const overlay = int(a.overlay, 0, 80, SITE_SECTION_DEFAULTS.overlay) / 100;
  const classes = [
    'sect',
    `bg-${background}`,
    background === 'gradient' ? `grad-${pick(a.bgGradient, SITE_SECTION_GRADIENTS, 'accent')}` : '',
    `pad-${pick(a.padding, SITE_SECTION_PADDINGS, 'medium')}`,
    `w-${pick(a.width, SITE_SECTION_WIDTHS, 'contained')}`,
    height !== 'auto' ? `h-${height}` : '',
    align !== 'top' ? `va-${align}` : '',
    visibleOn !== 'all' ? `only-${visibleOn}` : '',
    inverse ? 'tone-inverse' : '',
  ];
  const style = [color && `--sect-color:${color}`, image && `--sect-image:url("${image}");--sect-overlay:${overlay}`].filter(Boolean).join(';');
  const anchor = typeof a.anchor === 'string' && /^[a-z0-9][a-z0-9-]{0,59}$/.test(a.anchor) ? a.anchor : null;
  return { className: classes.filter(Boolean).join(' '), style, anchor, animation: animation === 'none' ? null : animation };
}
export function sectionLayoutFor(columns) {
  return SITE_SECTION_LAYOUTS.find((layout) => layout.split('-').length === columns) ?? '1';
}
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
function isRecord(value) {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
function str(value, max = SITE_DOCUMENT_LIMITS.maxAttrLength) {
  return typeof value === 'string' ? value.slice(0, max) : '';
}
function oneOf(value, allowed, fallback) {
  return typeof value === 'string' && allowed.includes(value) ? value : fallback;
}
function int(value, min, max, fallback) {
  const n = typeof value === 'number' ? value : typeof value === 'string' ? Number(value) : NaN;
  if (!Number.isFinite(n))
    return fallback;
  return Math.min(max, Math.max(min, Math.round(n)));
}
export function sanitizeSiteHref(value) {
  const raw = str(value).trim();
  if (!raw)
    return null;
  if (raw.startsWith('#'))
    return /^#[\w-]{1,120}$/.test(raw) ? raw : null;
  if (raw.startsWith('/')) {
    if (raw.startsWith('//') || raw.includes('\\'))
      return null;
    return /^\/[\w\-./~%?=&#+:@]*$/.test(raw) ? raw : null;
  }
  try {
    const url = new URL(raw);
    if (url.protocol === 'http:' || url.protocol === 'https:' || url.protocol === 'mailto:')
      return url.toString();
  }
  catch {
    return null;
  }
  return null;
}
export const SITE_ASSET_PATH_PREFIX = '/s/_/a/';
export function sanitizeSiteImageSrc(value) {
  const raw = str(value).trim();
  if (!raw)
    return null;
  if (raw.startsWith('/'))
    return /^\/s\/_\/a\/[a-z0-9]{20,32}\.(png|jpe?g|gif|webp|avif)$/.test(raw) ? raw : null;
  try {
    const url = new URL(raw);
    return url.protocol === 'https:' ? url.toString() : null;
  }
  catch {
    return null;
  }
}
export function parseSiteVideo(input) {
  const raw = str(input).trim();
  if (!raw)
    return null;
  const youtube = raw.match(/(?:youtube\.com\/(?:watch\?v=|embed\/|shorts\/|live\/)|youtu\.be\/)([\w-]{11})/);
  if (youtube)
    return { provider: 'youtube', videoId: youtube[1] };
  const twitchVideo = raw.match(/twitch\.tv\/videos\/(\d{5,15})/);
  if (twitchVideo)
    return { provider: 'twitch', videoId: `v${twitchVideo[1]}` };
  const twitchChannel = raw.match(/twitch\.tv\/([A-Za-z0-9_]{3,25})\/?$/);
  if (twitchChannel)
    return { provider: 'twitch', videoId: twitchChannel[1].toLowerCase() };
  const vimeo = raw.match(/vimeo\.com\/(\d{5,12})/);
  if (vimeo)
    return { provider: 'vimeo', videoId: vimeo[1] };
  return null;
}
function isValidVideoId(provider, id) {
  if (provider === 'youtube')
    return /^[\w-]{11}$/.test(id);
  if (provider === 'twitch')
    return /^(v\d{5,15}|[a-z0-9_]{3,25})$/.test(id);
  if (provider === 'vimeo')
    return /^\d{5,12}$/.test(id);
  return false;
}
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
function plainSection(content) {
  return { type: 'section', attrs: { ...SITE_SECTION_DEFAULTS, padding: 'none' }, content: [{ type: 'column', content }] };
}
export function isSectionedDocument(doc) {
  return doc.content.length > 0 && doc.content.every((node) => node.type === 'section');
}
export function sectionizeSiteDocument(doc) {
  if (doc.content.length === 0) {
    return { type: 'doc', content: [{ type: 'section', attrs: { ...SITE_SECTION_DEFAULTS }, content: [{ type: 'column', content: [{ type: 'paragraph' }] }] }] };
  }
  const out = [];
  let run = [];
  const flush = () => {
    if (run.length > 0)
      out.push(plainSection(run));
    run = [];
  };
  for (const node of doc.content) {
    if (node.type === 'section') {
      flush();
      out.push(node);
      continue;
    }
    if (node.type === 'banner' || (node.type === 'heading' && Number(node.attrs?.level ?? 2) <= 2))
      flush();
    run.push(node);
    if (node.type === 'banner')
      flush();
  }
  flush();
  return { type: 'doc', content: out };
}
function safeParse(value) {
  try {
    return JSON.parse(value);
  }
  catch {
    return null;
  }
}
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
