// The bubble of an “i” (`info_tip.html`): the hover and the focus open it, Escape or a
// click elsewhere close it, as `popover="auto"` does.
import { placeByButton } from 'kotbo/place';

/** The time to go from the button to the bubble. */
const PATIENCE = 160;

const isMouse = ({ pointerType }) => pointerType === 'mouse';

function follow(button) {
  const bubble = document.getElementById(button.getAttribute('aria-controls'));
  let closing;
  const place = () => placeByButton(bubble, button);
  const close = () => bubble.hidePopover();
  const stay = () => clearTimeout(closing);
  const closeSoon = () => {
    stay();
    closing = setTimeout(close, PATIENCE);
  };
  const open = () => {
    stay();
    if (bubble.matches(':popover-open')) return;
    bubble.showPopover();
    place();
  };
  // Its preview takes its size once drawn.
  const size = new ResizeObserver(place);

  button.addEventListener('click', open);
  button.addEventListener('focus', open);
  button.addEventListener('blur', closeSoon);
  button.addEventListener('pointerenter', (event) => { if (isMouse(event)) open(); });
  for (const part of [button, bubble]) part.addEventListener('pointerleave', (event) => { if (isMouse(event)) closeSoon(); });
  bubble.addEventListener('pointerenter', stay);
  bubble.addEventListener('toggle', ({ newState }) => {
    const isOpen = newState === 'open';
    button.setAttribute('aria-expanded', String(isOpen));
    if (isOpen) {
      size.observe(bubble);
      addEventListener('scroll', close, { passive: true });
    } else {
      size.disconnect();
      removeEventListener('scroll', close);
    }
  });
}

const followAll = (root) => root.querySelectorAll('[data-info-tip]').forEach(follow);
followAll(document);
document.addEventListener('kotbo:added', ({ target }) => followAll(target));
