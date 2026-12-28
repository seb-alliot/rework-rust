// The marks and the alignment of the text, and the links it may hold.
import { Mark } from 'kotbo/rich-editor';
import { TextAlign } from 'kotbo/rich-editor';
import { SITE_HIGHLIGHT_COLORS, sanitizeSiteHref } from 'kotbo/site';

export const SiteHighlight = Mark.create({
  name: 'highlight',
  addAttributes() {
    return { color: { default: 'accent' } };
  },
  parseHTML() {
    return [{ tag: 'mark', getAttrs: (el) => ({ color: el.dataset.color ?? 'accent' }) }];
  },
  renderHTML({ HTMLAttributes }) {
    const color = SITE_HIGHLIGHT_COLORS.includes(String(HTMLAttributes.color)) ? HTMLAttributes.color : 'accent';
    return ['mark', { 'data-color': color, class: `hl-${color}` }, 0];
  },
});
export function isAllowedSiteUri(url) {
  return sanitizeSiteHref(url) !== null;
}
export const SiteTextAlign = TextAlign.extend({
  addGlobalAttributes() {
    const { types, alignments, defaultAlignment } = this.options;
    return [
      {
        types,
        attributes: {
          textAlign: {
            default: defaultAlignment,
            parseHTML: (element) => {
              const fromClass = alignments.find((a) => element.classList.contains(`site-align-${a}`));
              const alignment = fromClass ?? element.style.textAlign;
              return alignments.includes(alignment) ? alignment : defaultAlignment;
            },
            renderHTML: (attributes) => alignments.includes(attributes.textAlign) ? { class: `site-align-${attributes.textAlign}` } : {},
          },
        },
      },
    ];
  },
});
