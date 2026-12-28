// How a section looks, and the documents cut into sections.
import { SITE_SECTION_LAYOUTS, SITE_SECTION_BACKGROUNDS, SITE_SECTION_GRADIENTS, SITE_SECTION_PADDINGS, SITE_SECTION_WIDTHS, SITE_SECTION_HEIGHTS, SITE_SECTION_ALIGNS, SITE_SECTION_ANIMATIONS, SITE_SECTION_VISIBILITY, SITE_SECTION_DEFAULTS } from './choices.js';
import { oneOf, int } from './values.js';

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
