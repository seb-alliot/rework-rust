// Places an opened menu by its button, above it when there is no room below,
// and moves between its links with the arrows.
const GAP = 8;

function place(menu, button) {
  const from = button.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = menu;
  const below = from.bottom + GAP;
  const above = from.top - GAP - height;
  const top = below + height > innerHeight && above > 0 ? above : below;
  const left = from.right - width >= GAP && from.left > innerWidth / 2 ? from.right - width : from.left;
  menu.style.top = `${top}px`;
  menu.style.left = `${Math.max(GAP, Math.min(left, innerWidth - width - GAP))}px`;
}

for (const menu of document.querySelectorAll('.menu[popover]')) {
  const button = document.querySelector(`[popovertarget="${CSS.escape(menu.id)}"]`);
  const links = [...menu.querySelectorAll('.menu__item')];

  menu.addEventListener('toggle', (event) => {
    if (event.newState !== 'open') return;
    place(menu, button);
    links[0]?.focus();
  });
  menu.addEventListener('keydown', (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    links[(links.indexOf(document.activeElement) + step + links.length) % links.length]?.focus();
  });
  // It stays where it opened: a scrolled page would leave it behind.
  addEventListener('scroll', () => menu.matches(':popover-open') && menu.hidePopover(), { passive: true });
}
