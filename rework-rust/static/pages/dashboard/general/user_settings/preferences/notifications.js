// The sounds and the notifications of the browser: its leave, asked on a click, and a try.
import { notices } from 'kotbo/notices';
import { set } from './choices.js';
import { desktopPermission, show } from './shown.js';
import { tab } from './tab.js';

const NOTIFICATION_ICON = '/icons/icon-192.png';

/** Asks `notification_sounds.js` for the sound of `tone`; whether it went out. */
export function play(tone) {
  const event = new CustomEvent('kotbo:play-sound', { detail: { tone, played: false } });
  document.dispatchEvent(event);
  return event.detail.played;
}

/** The browser only shows its question on a click. */
async function askDesktopPermission() {
  const current = desktopPermission();
  if (current !== 'default') return current;
  try {
    return await Notification.requestPermission();
  } catch {
    return desktopPermission();
  }
}

/** Says why the notifications can't be shown; whether they can. */
function isAllowed(permission) {
  if (permission === 'unsupported') notices.warning(tab.said.us_notif_unavailable);
  else if (permission !== 'granted') notices.error(tab.said.us_notif_denied);
  return permission === 'granted';
}

export async function toggleNotifications(name, on) {
  if (name === 'desktopNotifications' && on && !isAllowed(await askDesktopPermission())) return show();
  set(name, on);
  // Without it, turning the sound on is heard by nobody.
  if (name === 'soundNotifications' && on) play('INFO');
}

/** Through the service worker when there is one: the only way on Android. */
async function notify(title, options) {
  try {
    const registration = await navigator.serviceWorker?.getRegistration();
    if (registration?.active) return await registration.showNotification(title, options);
  } catch {
    // The constructor below.
  }
  try {
    new Notification(title, options);
  } catch {
    // Nothing more to try.
  }
}

export async function testNotifications() {
  const permission = await askDesktopPermission();
  const played = tab.prefs.soundNotifications === true && play('INFO');
  if (permission === 'granted') {
    await notify('Kotbo', {
      body: tab.said.us_notif_preview_body,
      icon: NOTIFICATION_ICON,
      badge: NOTIFICATION_ICON,
      tag: 'kotbo-notif-summary',
      renotify: true,
      // The system keeps quiet when our sound went out, or when sounds are off.
      silent: played || tab.prefs.soundNotifications !== true,
    });
  }
  show();
  if (isAllowed(permission)) notices.success(tab.said.us_notif_preview_sent);
}
