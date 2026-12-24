// Places an opened menu by its button and moves between its items with the
// arrows. The menus drawn after the page loaded work too.
import { placeByButton } from 'kotbo/place';

const itemsOf = (menu) => [...menu.querySelectorAll('.menu__item')];

// `toggle` doesn't bubble.
document.addEventListener('toggle', ({ target: menu, newState }) => {
  if (newState !== 'open' || !menu.matches('.menu[popover]')) return;
  placeByButton(menu, document.querySelector(`[popovertarget="${CSS.escape(menu.id)}"]`));
  itemsOf(menu)[0]?.focus();
}, { capture: true });

document.addEventListener('keydown', (event) => {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  const menu = step && event.target.closest('.menu[popover]');
  if (!menu) return;
  event.preventDefault();
  const items = itemsOf(menu);
  items[(items.indexOf(document.activeElement) + step + items.length) % items.length]?.focus();
});

document.addEventListener('click', ({ target }) => {
  target.closest('button.menu__item')?.closest('.menu[popover]')?.hidePopover();
});

// One that waits (`data-undo` of `swapped_forms.js`) keeps its click for itself.
document.addEventListener('click', ({ target }) => {
  target.closest('button.menu__item[data-undo]')?.closest('.menu[popover]')?.hidePopover();
}, { capture: true });

// It stays where it opened: a scrolled page would leave it behind.
addEventListener('scroll', () => {
  for (const menu of document.querySelectorAll('.menu:popover-open')) menu.hidePopover();
}, { passive: true });
