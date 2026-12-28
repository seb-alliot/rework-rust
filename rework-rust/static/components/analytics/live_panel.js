// Fills `components/analytics/live_panel.html` from what the bot says every 5
// seconds on the dashboard's WebSocket, once the page asked it for the server. The
// panel may leave the page, replaced by htmx: it is then followed no more.
import { labeled } from 'kotbo/labeled';

const FIRST_WAIT = 2000;
const LONGEST_WAIT = 60_000;

const locale = document.documentElement.lang || undefined;
const number = (value) => (value ?? 0).toLocaleString(locale);
const timeOf = (iso) => new Date(iso).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
const said = (template, values) => Object.entries(values)
  .reduce((text, [key, value]) => text.replaceAll(`{${key}}`, value), template ?? '');

function show(panel, snap) {
  const { dataset } = panel;
  panel.querySelector('.live__dot').classList.remove('live__dot--off');
  panel.querySelector('[data-live-sub]').textContent =
    `${said(dataset.window, { minutes: String(snap.windowMinutes) })} · ${said(dataset.updated, { time: timeOf(snap.at) })}`;
  panel.querySelector('[data-live-denied]').hidden = true;
  panel.querySelector('[data-live-body]').hidden = false;

  for (const field of panel.querySelectorAll('[data-live]')) {
    const key = field.dataset.live;
    if (key === 'joins') {
      field.textContent = `${snap.joins > 0 ? '+' : ''}${number(snap.joins)}`;
      if (snap.leaves > 0) {
        const minus = Object.assign(document.createElement('span'), { className: 'live__minus' });
        minus.textContent = ` −${number(snap.leaves)}`;
        field.append(minus);
      }
    } else {
      field.textContent = number(snap[key]);
    }
  }

  const bars = panel.querySelector('[data-live-bars]');
  const most = Math.max(1, ...snap.minutes.map((minute) => minute.messages));
  bars.setAttribute('aria-label', said(dataset.barsLabel, { total: number(snap.messages) }));
  bars.replaceChildren(...snap.minutes.map((minute) => {
    const bar = Object.assign(document.createElement('span'), { className: 'live__bar' });
    bar.style.height = `${Math.max(4, (minute.messages / most) * 100)}%`;
    bar.title = labeled(timeOf(minute.at), number(minute.messages));
    return bar;
  }));

  for (const list of panel.querySelectorAll('[data-live-list]')) {
    const key = list.dataset.liveList;
    const rows = snap[key] ?? [];
    panel.querySelector(`[data-live-empty="${key}"]`).hidden = rows.length > 0;
    list.replaceChildren(...rows.map((row) => {
      const item = Object.assign(document.createElement('li'), { className: 'live__row' });
      const sheet = key === 'channels' && row.channelId ? `/dashboard/${panel.dataset.guild}/analytics/channels/${encodeURIComponent(row.channelId)}` : null;
      const name = sheet ? Object.assign(document.createElement('a'), { className: 'sheet-link', href: sheet }) : document.createElement('span');
      name.textContent = key === 'channels' ? `#${row.name ?? '?'}` : (row.name ?? '?');
      const count = Object.assign(document.createElement('span'), { className: 'live__count' });
      count.textContent = number(key === 'channels' ? row.messages : row.members);
      item.append(name, count);
      return item;
    }));
  }

  const partial = panel.querySelector('[data-live-partial]');
  partial.hidden = Date.now() - Date.parse(snap.since) >= snap.windowMinutes * 60_000;
  partial.textContent = said(dataset.partial, { time: timeOf(snap.since) });
}

function deny(panel) {
  const sub = panel.querySelector('[data-live-sub]');
  sub.textContent = sub.dataset.denied;
  panel.querySelector('[data-live-denied]').hidden = false;
  panel.querySelector('[data-live-body]').hidden = true;
}

function follow(panel) {
  const { guild } = panel.dataset;
  let tries = 0;
  // Unfolded, it isn't folded: only the overview's can be.
  if (!panel.classList.contains('live--compact')) {
    panel.querySelector('summary').addEventListener('click', (event) => event.preventDefault());
  }
  let socket;
  let retry;
  let isOver = false;
  const connect = () => {
    socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
    socket.addEventListener('open', () => {
      tries = 0;
      socket.send(JSON.stringify({ type: 'analytics_live_subscribe', guildId: guild }));
    });
    socket.addEventListener('message', ({ data }) => {
      let event;
      try {
        event = JSON.parse(data);
      } catch {
        return;
      }
      if (event.guildId !== guild) return;
      if (event.type === 'analytics_live') show(panel, event);
      else if (event.type === 'analytics_live_denied') deny(panel);
    });
    socket.addEventListener('close', () => {
      if (isOver) return;
      panel.querySelector('.live__dot').classList.add('live__dot--off');
      tries += 1;
      retry = setTimeout(connect, Math.min(LONGEST_WAIT, FIRST_WAIT * 2 ** (tries - 1)));
    });
  };
  const leave = () => {
    if (socket.readyState === WebSocket.OPEN) {
      socket.send(JSON.stringify({ type: 'analytics_live_unsubscribe', guildId: guild }));
    }
  };
  addEventListener('pagehide', leave);
  followed.set(panel, () => {
    isOver = true;
    clearTimeout(retry);
    removeEventListener('pagehide', leave);
    leave();
    socket.close();
  });
  connect();
}

/** What stops each panel followed. */
const followed = new Map();

function followAll(within) {
  for (const [panel, stop] of followed) {
    if (panel.isConnected) continue;
    stop();
    followed.delete(panel);
  }
  for (const panel of within.querySelectorAll('[data-live-panel]')) if (!followed.has(panel)) follow(panel);
}
followAll(document);
document.addEventListener('kotbo:added', ({ target }) => followAll(target));
