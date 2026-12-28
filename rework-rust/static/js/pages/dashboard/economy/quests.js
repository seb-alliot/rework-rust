// The templates and the form open above the list, which may be far below: each is brought
// into view as it opens.
const known = new WeakSet(document.querySelectorAll('[data-revealed]'));

document.addEventListener('kotbo:replaced', ({ target }) => {
  // Those a page comes with aren't opened by the member.
  if (target.id === 'main-content') {
    target.querySelectorAll('[data-revealed]').forEach((panel) => known.add(panel));
    return;
  }
  const opened = [...document.querySelectorAll('[data-revealed]')].find((panel) => !known.has(panel));
  if (!opened) return;
  known.add(opened);
  requestAnimationFrame(() => opened.scrollIntoView({ behavior: 'smooth', block: 'start' }));
});
