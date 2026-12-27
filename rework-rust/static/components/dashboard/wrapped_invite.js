// The Wrapped of the server, once it is open: its links in the menu and in the top
// bar, the banner above the page, and the portal every link to it goes through.
import { wouldAsk } from 'kotbo/show';

const PORTAL_KEY = 'kotbo_wrapped_portal';

const invite = document.querySelector('[data-wrapped-invite]');
const { guild } = document.body.dataset;
const OPEN_KEY = `kotbo_wrapped_open_${guild}`;
const SEEN_KEY = `kotbo_wrapped_seen_${guild}`;

/** Asked once a session. */
async function isOpen() {
  const kept = sessionStorage.getItem(OPEN_KEY);
  if (kept !== null) return kept === 'true';
  const response = await fetch(`/api/user/wrapped/guilds/${guild}/status`, { headers: { Accept: 'application/json' } });
  if (!response.ok) return false;
  const { available, open, route } = await response.json();
  const answer = open && available && route !== 'none';
  sessionStorage.setItem(OPEN_KEY, String(answer));
  return answer;
}

/** The scalloped outline of a rectangle with round corners: the waves of the round
 * sticker, at its real size. */
function scallops(width, height, radius = 30, depth = 5, wave = 24) {
  const r = Math.min(radius, width / 2, height / 2);
  const w = width - 2 * r;
  const h = height - 2 * r;
  const arc = (Math.PI / 2) * r;
  const total = 2 * (w + h) + 4 * arc;
  // A whole number of waves, for the outline to close without a break.
  const step = total / Math.max(1, Math.round(total / wave));

  // Its length, then the point at a distance and what is outside of it.
  const side = (length, x, y, dx, dy) => [length, (d) => [x + dx * d, y + dy * d, dy, -dx]];
  const corner = (cx, cy, from) => [arc, (d) => {
    const angle = from + d / r;
    return [cx + r * Math.cos(angle), cy + r * Math.sin(angle), Math.cos(angle), Math.sin(angle)];
  }];
  const parts = [
    side(w, r, 0, 1, 0), corner(width - r, r, -Math.PI / 2),
    side(h, width, r, 0, 1), corner(width - r, height - r, 0),
    side(w, width - r, height, -1, 0), corner(r, height - r, Math.PI / 2),
    side(h, 0, height - r, 0, -1), corner(r, r, Math.PI),
  ];

  const points = [];
  let start = 0;
  let at = 0;
  for (const [length, pointAt] of parts) {
    for (; at < start + length; at += 2) {
      const [x, y, outX, outY] = pointAt(at - start);
      const inset = depth * (1 - Math.abs(Math.sin((Math.PI * at) / step)));
      points.push(`${(x - outX * inset).toFixed(1)}px ${(y - outY * inset).toFixed(1)}px`);
    }
    start += length;
  }
  return `polygon(${points.join(', ')})`;
}

const loaded = (link) => new Promise((resolve) => {
  link.addEventListener('load', resolve, { once: true });
  link.addEventListener('error', resolve, { once: true });
});

async function show() {
  const made = invite.content.cloneNode(true);
  const [{ drawLogoIn, shineUnderPointer }, { throughPortal }] = await Promise.all([import('kotbo/wrapped-art'), import('kotbo/wrapped-portal')]);
  const styles = [...made.querySelectorAll('link')];
  const ready = Promise.all(styles.map(loaded));
  document.head.append(...styles);
  document.body.append(made.querySelector('template'));
  await ready;

  /** Leaves under the portal, which the page of the Wrapped goes on with. */
  const enter = (from, address) => throughPortal(from, () => {
    sessionStorage.setItem(PORTAL_KEY, '1');
    location.assign(address);
    // Until the page is shown again, if the member comes back to it.
    return new Promise((resolve) => { addEventListener('pageshow', () => resolve(), { once: true }); });
  });

  const banner = made.querySelector('.wrapped-invite');
  if (localStorage.getItem(SEEN_KEY) !== '1') {
    const sticker = banner.firstElementChild;
    const putOff = () => {
      localStorage.setItem(SEEN_KEY, '1');
      banner.remove();
    };
    banner.querySelector('[data-puts-off-wrapped]').addEventListener('click', putOff);
    banner.querySelector('[data-opens-wrapped]').addEventListener('click', () => {
      localStorage.setItem(SEEN_KEY, '1');
      const address = `/wrapped?guild=${guild}`;
      // The portal would hide the question.
      if (wouldAsk()) location.assign(address);
      else enter(sticker, address);
    });
    const main = document.getElementById('main-content');
    main.prepend(banner);
    document.addEventListener('kotbo:shown', () => { if (localStorage.getItem(SEEN_KEY) !== '1') main.prepend(banner); });
    new ResizeObserver(() => {
      if (sticker.offsetWidth) sticker.style.clipPath = scallops(sticker.offsetWidth, sticker.offsetHeight);
    }).observe(sticker);
  }
  const showLinks = () => {
    for (const mark of document.querySelectorAll('[data-wrapped-mark]:empty')) drawLogoIn(mark, Number(mark.dataset.wrappedMark));
    for (const link of document.querySelectorAll('[data-wrapped-link]')) link.hidden = false;
  };
  showLinks();
  // Those of the menu of a phone come later.
  document.addEventListener('kotbo:phone-sheets', showLinks);
  // Drawn again with the page.
  document.addEventListener('kotbo:shown', showLinks);
  shineUnderPointer();

  addEventListener('click', (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = event.target instanceof Element ? event.target.closest('a[href^="/wrapped"]') : null;
    if (!link || link.target || wouldAsk()) return;
    event.preventDefault();
    enter(link, link.href);
  }, { capture: true });
}

// Without an answer, the page goes without it.
if (invite) isOpen().then((answer) => answer && show()).catch(() => null);
