// The templates and the form open above the list, which may be far below: each is brought
// into view as it opens.
const known = new WeakSet(document.querySelectorAll('[data-revealed]'));

document.addEventListener('kotbo:replaced', () => {
  const opened = [...document.querySelectorAll('[data-revealed]')].find((panel) => !known.has(panel));
  if (!opened) return;
  known.add(opened);
  requestAnimationFrame(() => opened.scrollIntoView({ behavior: 'smooth', block: 'start' }));
});
