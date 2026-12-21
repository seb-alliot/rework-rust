// Applies the values the server computed (a bar's width, a rank's color): the
// CSP refuses `style="…"`, components write them in `data-style="…"`.
// Some of these values are chosen by members: anything outside this list is
// ignored, so that a color can't move or cover the page.
const ALLOWED = new Set([
  'background', 'clip-path', 'color', 'flex', 'font-size', 'height', 'left', 'stroke', 'transform', 'width',
]);

/** Styles `root`'s elements. To call again on HTML added after the page loaded. */
export function applyComputedStyles(root = document) {
  for (const element of root.querySelectorAll('[data-style]')) {
    for (const declaration of element.dataset.style.split(';')) {
      const colon = declaration.indexOf(':');
      const property = declaration.slice(0, colon).trim();
      const value = declaration.slice(colon + 1).trim();
      const allowed = ALLOWED.has(property) || property.startsWith('--');
      if (colon > 0 && allowed && !/url|image|\\/i.test(value)) element.style.setProperty(property, value);
    }
  }
}

applyComputedStyles();
