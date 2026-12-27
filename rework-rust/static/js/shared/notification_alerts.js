// The notifications that come in while a page is open: the bell of the top bar follows
// them, and they are announced as the member picked in their preferences.
//   sounds              one, that of the most serious
//   desktop             by the system when nobody looks at the page, else in the page
// Several tabs hear of the same one: the first to claim it announces it.
import { followChanges } from 'kotbo/live';
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { openPage } from 'kotbo/show';

const ICON = '/icons/icon-192.png';
const SEVERITY = ['INFO', 'SUCCESS', 'WARNING', 'ERROR'];
const NOTICE = { INFO: 'info', SUCCESS: 'success', WARNING: 'warning', ERROR: 'error' };
/** More at once are told by a single notification of the system. */
const MOST_ALONE = 3;
const CLAIMED_KEY = 'kotbo_notif_announced';
const MOST_CLAIMED = 200;
/** What this tab already knows of: when the last notification changed, and when it asked. */
const SEEN_KEY = 'kotbo_inbox_seen';
const FRESH_FOR = 30_000;
/** What the server says only covers the one of the page. */
const ANYWAY_EVERY = 60_000;
const SOUNDS_APART = 1200;

let lastSound = 0;

const bell = () => document.getElementById('topbar-inbox');
const read = (id) => send('PATCH', `/api/dashboard/notifications/${id}`, { read: true }).catch(() => {});
const shortened = (text, most) => (text.length > most ? `${text.slice(0, most - 1)}…` : text);

/** Whether a sound goes out; one just before is enough. */
function play(tone) {
  if (Date.now() - lastSound < SOUNDS_APART) return true;
  const event = new CustomEvent('kotbo:play-sound', { detail: { tone, played: false } });
  document.dispatchEvent(event);
  if (event.detail.played) lastSound = Date.now();
  return event.detail.played;
}

/** Those no other tab has announced. */
async function claim(items) {
  const keyOf = ({ id, updated_at: at }) => `${id}:${at}`;
  const run = () => {
    let claimed = [];
    try {
      claimed = JSON.parse(localStorage.getItem(CLAIMED_KEY)) ?? [];
    } catch {
      // Nothing was kept.
    }
    const left = items.filter((item) => !claimed.includes(keyOf(item)));
    try {
      if (left.length) localStorage.setItem(CLAIMED_KEY, JSON.stringify([...claimed, ...left.map(keyOf)].slice(-MOST_CLAIMED)));
    } catch {
      // Storage refused: each tab announces for itself.
    }
    return left;
  };
  return navigator.locks ? navigator.locks.request('kotbo-notif-announce', run) : run();
}

async function open(id, href) {
  focus();
  if (id) await read(id);
  if (href) openPage(href);
}

/** Through the service worker when there is one: the only way on Android. */
async function showBySystem({ id, title, body, href, tone }, silent) {
  const options = {
    body,
    icon: ICON,
    badge: ICON,
    tag: id ? `kotbo-notif-${id}` : 'kotbo-notif-summary',
    renotify: !id,
    silent,
    // An error stays until it is dealt with.
    requireInteraction: tone === 'ERROR',
    data: { id, link: href },
  };
  try {
    const registration = await navigator.serviceWorker?.getRegistration();
    if (registration?.active) return await registration.showNotification(title, options);
  } catch {
    // The constructor below.
  }
  try {
    const shown = new Notification(title, options);
    shown.onclick = () => {
      shown.close();
      open(id, href);
    };
  } catch {
    // Nothing more to try.
  }
}

function showInPage({ id, title, message, tone, href }, view) {
  const text = message ? `${title} · ${shortened(message, 120)}` : title;
  const link = href && { href, textContent: view, onclick: () => { read(id); } };
  notices[NOTICE[tone]](text, { time: 7000, link: link || undefined });
}

async function announce({ items, view, many }) {
  const { soundNotifications, desktopNotifications } = window.kotboLooks.kept('kotbo_prefs') ?? {};
  if (!soundNotifications && !desktopNotifications) return;
  const fresh = await claim(items);
  if (!fresh.length) return;

  const tone = SEVERITY[Math.max(...fresh.map((item) => SEVERITY.indexOf(item.tone)))];
  const played = Boolean(soundNotifications) && play(tone);
  if (!desktopNotifications) return;
  if (document.visibilityState === 'visible' && document.hasFocus()) {
    for (const item of fresh.slice(0, MOST_ALONE)) showInPage(item, view);
    return;
  }
  if (!('Notification' in window) || Notification.permission !== 'granted') return;
  // The system keeps quiet when our sound went out, or when sounds are off.
  const silent = played || !soundNotifications;
  if (fresh.length > MOST_ALONE) {
    await showBySystem({ id: null, title: 'Kotbo', body: many.replace('{count}', fresh.length), href: bell().getAttribute('href'), tone }, silent);
    return;
  }
  for (const item of fresh) await showBySystem({ ...item, body: shortened(item.message, 300) }, silent);
}

const seen = () => JSON.parse(sessionStorage.getItem(SEEN_KEY) ?? 'null');

async function update() {
  const shown = bell();
  const response = await fetch(`${shown.getAttribute('href')}/bell`, { headers: { 'HX-Request': 'true' } }).catch(() => null);
  if (!response?.ok || response.redirected) return;
  const drawn = new DOMParser().parseFromString(await response.text(), 'text/html').getElementById('topbar-inbox');
  if (!drawn) return;
  const news = JSON.parse(drawn.dataset.news);
  delete drawn.dataset.news;
  if (!shown.isEqualNode(drawn)) bell().replaceWith(drawn);
  // The first answer is only what the next ones are compared with.
  const before = seen();
  sessionStorage.setItem(SEEN_KEY, JSON.stringify({ latest: news.latest, at: Date.now() }));
  if (!before) return;
  const items = news.items.filter((item) => item.updated_at > before.latest);
  if (items.length) await announce({ ...news, items });
}

if (bell()) {
  // The notification clicked in the system, which the service worker hands on.
  navigator.serviceWorker?.addEventListener('message', ({ data }) => {
    if (data?.type !== 'KOTBO_NOTIFICATION_OPEN') return;
    open(typeof data.id === 'string' ? data.id : null, typeof data.link === 'string' ? data.link : null);
  });
  navigator.serviceWorker?.startMessages();
  followChanges(['notifications_updated'], update, { anywayEvery: ANYWAY_EVERY });
  if (Date.now() - (seen()?.at ?? 0) > FRESH_FOR) update();
}
