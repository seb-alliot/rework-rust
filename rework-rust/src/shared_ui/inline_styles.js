// Applies the styles the shared components compute (a bar's width, a color): the CSP refuses
// `style="…"`, they are written in `data-kotbo-style="…"`. Members choose some of these
// values: what is not in this list is ignored, so that a color can't cover the page.
(() => {
  const ALLOWED = new Set([
    'background', 'background-color', 'border-radius', 'color', 'display', 'fill', 'flex', 'grid-column',
    'height', 'min-height', 'stroke', 'transform', 'visibility', 'width',
  ]);

  function apply(element) {
    for (const declaration of element.dataset.kotboStyle.split(';')) {
      const colon = declaration.indexOf(':');
      const property = declaration.slice(0, colon).trim();
      const value = declaration.slice(colon + 1).trim();
      const allowed = ALLOWED.has(property) || property.startsWith('--');
      if (colon > 0 && allowed && !/url|image|\\/i.test(value)) element.style.setProperty(property, value);
    }
    // Read once: the scripts change these styles afterwards, and move the elements around.
    element.removeAttribute('data-kotbo-style');
  }

  function applyIn(root) {
    if (root.matches?.('[data-kotbo-style]')) apply(root);
    for (const element of root.querySelectorAll('[data-kotbo-style]')) apply(element);
  }

  // Also what htmx or a script adds later, before it is painted.
  new MutationObserver((records) => {
    for (const { addedNodes } of records) {
      for (const node of addedNodes) if (node.nodeType === Node.ELEMENT_NODE) applyIn(node);
    }
  }).observe(document.documentElement, { childList: true, subtree: true });
  applyIn(document);
})();
