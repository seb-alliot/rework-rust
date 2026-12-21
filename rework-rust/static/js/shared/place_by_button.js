// Places an opened popover by its button: above it when there is no room below,
// and always within the window.
const GAP = 8;

export function placeByButton(popover, button) {
  const from = button.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = popover;
  const below = from.bottom + GAP;
  const above = from.top - GAP - height;
  const top = below + height > innerHeight ? (above > 0 ? above : innerHeight - height - GAP) : below;
  const left = from.right - width >= GAP && from.left > innerWidth / 2 ? from.right - width : from.left;
  // Without the scroll bar, unlike `innerWidth`.
  const { clientWidth } = document.documentElement;
  popover.style.top = `${Math.max(GAP, top)}px`;
  popover.style.left = `${Math.max(GAP, Math.min(left, clientWidth - width - GAP))}px`;
}
