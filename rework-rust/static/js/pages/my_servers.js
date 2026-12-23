// The member's servers: `pages/my_servers.html`. The list comes from Discord
// through `/api/user/servers`: those with the bot open their dashboard, the
// others have the button that adds it. The servers opened last come first.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const RECENT_KEY = 'kotbo_servers_recent';
const MOST_RECENT = 8;
const ADMIN_RIGHTS = '8';
const DETAILED_RIGHTS = '1505284844791';
/** On a domain of its own, the bot's arrival is waited for here: 20 times, two minutes. */
const ASK_EVERY = 6000;
const MOST_TRIES = 20;
const SWIPE = 22;

const page = document.querySelector('.servers');
const said = JSON.parse(page.dataset.said);
const one = (name) => document.querySelector(`[data-${name}]`);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');

let servers = [];
let clientId = '';
let isUnavailable = false;
let isLoading = true;
/** `with` or `add`; the first one that has servers until the member picks. */
let picked = null;
let recents = [];
/** The server whose invitation is leaving, and the one waited for. */
let leavingFor = null;
let awaited = null;
let asking;
let isWhiteLabel = false;
let invited = null;
let swipedAt = 0;

try {
  const saved = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]');
  if (Array.isArray(saved)) recents = saved.filter((id) => typeof id === 'string');
} catch {
  // Unreadable: Discord's order is kept.
}

const equipped = () => {
  const rank = (id) => (recents.includes(id) ? recents.indexOf(id) : recents.length);
  return servers.filter((server) => server.botPresent).sort((a, b) => rank(a.id) - rank(b.id));
};
const missing = () => servers.filter((server) => !server.botPresent);
const shownTab = () => picked ?? (equipped().length ? 'with' : 'add');

function iconOf({ id, icon }) {
  const name = typeof icon === 'string' ? icon.trim() : '';
  if (!name) return null;
  if (name.startsWith('https://') || name.startsWith('http://')) return name;
  return `https://cdn.discordapp.com/icons/${id}/${name}.${name.startsWith('a_') ? 'gif' : 'png'}`;
}

function remember(id) {
  recents = [id, ...recents.filter((other) => other !== id)].slice(0, MOST_RECENT);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(recents));
    // The Svelte dashboard opens on the same server.
    localStorage.setItem('kotbo_guild_id', id);
  } catch {
    // The order is only a comfort.
  }
}

function open(id) {
  remember(id);
  location.assign(`/dashboard/${id}`);
}

function rowOf(server, isFirst) {
  const content = document.querySelector('template[data-server-row]').content.cloneNode(true);
  let row = content.firstElementChild;
  const [image, letter] = row.querySelectorAll('.servers__icon');
  const icon = iconOf(server);
  if (icon) {
    image.src = icon;
    image.hidden = false;
  } else {
    letter.textContent = server.name.charAt(0).toUpperCase();
    letter.hidden = false;
  }
  row.querySelector('.list-row__label').textContent = server.name;
  row.querySelector('.list-row__description').textContent = server.owner ? said.srv_owner : said.srv_admin;
  const waiting = row.querySelector('[data-waiting]');
  const add = row.querySelector('[data-adds]');
  if (server.botPresent) {
    const link = document.createElement('a');
    link.className = row.className;
    link.href = `/dashboard/${server.id}`;
    waiting.remove();
    add.remove();
    link.append(...row.childNodes);
    row = link;
  } else if (clientId) {
    waiting.hidden = awaited !== server.id;
    add.hidden = awaited === server.id;
    add.disabled = leavingFor === server.id;
    add.classList.toggle('btn-primary', isFirst);
    add.classList.toggle('btn-secondary', !isFirst);
    add.setAttribute('aria-label', filled(said.srv_add_named, { server: server.name }));
    add.querySelector('span').textContent = isFirst ? said.srv_add_first : said.srv_add;
  }
  row.dataset.server = server.id;
  return row;
}

/** Without a search, the recent servers; else those that match, with the bot first. */
function showResults() {
  const needle = one('servers-query').value.trim().toLowerCase();
  const found = needle ? servers.filter((server) => server.name.toLowerCase().includes(needle)) : equipped().slice(0, 4);
  const groups = needle
    ? [[said.srv_tab_with, found.filter((server) => server.botPresent)], [said.srv_tab_add, found.filter((server) => !server.botPresent)]]
    : [[said.srv_recent, found]];
  one('clears-query').hidden = !needle;
  one('servers-no-result').hidden = found.length > 0;
  one('servers-results').replaceChildren(...groups.filter(([, list]) => list.length).map(([title, list]) => {
    const group = document.querySelector('template[data-server-group]').content.cloneNode(true).firstElementChild;
    group.setAttribute('aria-label', title);
    group.querySelector('h2').textContent = title;
    group.querySelector('.list-group__rows').append(...list.map((server) => rowOf(server, false)));
    return group;
  }));
  return found;
}

function show() {
  const withBot = equipped();
  const without = missing();
  const isFirstTime = servers.length > 0 && withBot.length === 0;
  const tab = shownTab();
  const rows = tab === 'with' ? withBot : without;
  const isEmpty = isLoading && servers.length === 0;

  one('servers-title').textContent = isFirstTime ? said.srv_title_first : said.srv_title_list;
  one('servers-sub').textContent = isEmpty ? said.srv_loading
    : isFirstTime ? said.srv_sub_first
      : filled(said.srv_sub_count, { withCount: withBot.length, addCount: without.length });
  one('servers-loading').hidden = !isEmpty;
  one('servers-unavailable').hidden = isEmpty || !isUnavailable;
  one('servers-list').hidden = isEmpty || isUnavailable;

  for (const button of document.querySelectorAll('[data-tab]')) {
    const isWith = button.dataset.tab === 'with';
    button.textContent = `${isWith ? said.srv_tab_with : said.srv_tab_add} ${isWith ? withBot.length : without.length}`;
    button.setAttribute('aria-selected', String(button.dataset.tab === tab));
  }
  one('servers-rows').replaceChildren(...rows.map((server, place) => rowOf(server, isFirstTime && place === 0)));
  one('servers-rows').dataset.shown = tab;

  const other = tab === 'with' ? 'add' : 'with';
  const others = tab === 'with' ? without.length : withBot.length;
  const none = one('servers-none');
  none.hidden = rows.length > 0;
  none.querySelector('p').textContent = servers.length === 0 ? said.srv_ready_none : tab === 'with' ? said.srv_empty_with : said.srv_ready_all;
  const next = none.querySelector('button');
  next.textContent = others > 0
    ? filled(said.srv_see_tab, { tab: other === 'with' ? said.srv_tab_with : said.srv_tab_add, count: others })
    : said.srv_refresh;
  next.dataset.otherTab = others > 0 ? other : '';

  const help = one('servers-missing');
  help.textContent = isFirstTime ? help.dataset.first : help.dataset.usual;
  one('invites').hidden = !clientId;
  if (one('servers-query').closest('dialog').open) showResults();
}

// --- The list ----------------------------------------------------------------

async function ask(refresh) {
  const response = await fetch(`/api/user/servers${refresh ? '?refresh=1' : ''}`, { headers: { Accept: 'application/json' } });
  const answer = await response.json().catch(() => null);
  if (!response.ok) throw new Error(typeof answer?.error === 'string' ? answer.error.trim() : '');
  return {
    guilds: Array.isArray(answer?.guilds) ? answer.guilds : [],
    clientId: typeof answer?.clientId === 'string' ? answer.clientId : '',
    isUnavailable: answer?.oauthUnavailable === true,
  };
}

function take(answer) {
  if (answer.isUnavailable) {
    // What is shown stays: a failed refresh doesn't empty the list.
    if (servers.length > 0) return notices.error(said.srv_refresh_failed);
    isUnavailable = true;
    clientId = answer.clientId;
    servers = [];
    return undefined;
  }
  servers = answer.guilds;
  clientId = answer.clientId;
  isUnavailable = false;
  return undefined;
}

async function load(refresh = false) {
  isLoading = true;
  show();
  try {
    take(await ask(refresh));
  } catch (error) {
    notices.error(error.message || said.srv_list_unavailable);
  }
  isLoading = false;
  show();
}

/** Asks again without the skeleton: what is shown stays until the answer. */
async function sync() {
  try {
    const answer = await ask(false);
    take(answer);
    const arrived = awaited && answer.guilds.find((guild) => guild.id === awaited)?.botPresent;
    if (arrived) {
      const id = awaited;
      stopWaiting();
      return open(id);
    }
    show();
  } catch {
    // In the background: nothing to say.
  }
  return undefined;
}

function stopWaiting() {
  clearInterval(asking);
  asking = undefined;
  awaited = null;
}

function waitFor(id) {
  stopWaiting();
  awaited = id;
  let tries = 0;
  asking = setInterval(() => {
    tries += 1;
    if (tries > MOST_TRIES) {
      stopWaiting();
      show();
    } else if (!document.hidden) sync();
  }, ASK_EVERY);
}

// --- Adding the bot ----------------------------------------------------------

function inviteAddress(rights, id) {
  const asked = new URLSearchParams({ client_id: clientId, permissions: rights, scope: 'bot applications.commands' });
  if (id) {
    asked.set('guild_id', id);
    asked.set('disable_guild_select', 'true');
  }
  return `https://discord.com/oauth2/authorize?${asked}`;
}

/** One click, Discord's screen, then back on the first steps: the bot sets the return. */
function installAddress(id, rights) {
  const asked = new URLSearchParams({ return: '1', perms: rights });
  if (id) asked.set('guild_id', id);
  return `/api/public/invite?${asked}`;
}

function install(id, rights = 'admin') {
  // Another Discord application, which doesn't come back: this tab waits for the bot.
  if (isWhiteLabel) {
    if (id) waitFor(id);
    window.open(inviteAddress(rights === 'admin' ? ADMIN_RIGHTS : DETAILED_RIGHTS, id ?? undefined), '_blank', 'noopener,noreferrer');
    return show();
  }
  leavingFor = id;
  show();
  return location.assign(installAddress(id, rights));
}

function showDetailed(isShown) {
  one('detailed').hidden = !isShown;
  one('shows-detailed').hidden = isShown;
  one('knows-risks').checked = false;
  document.querySelector('[data-installs="detailed"]').disabled = true;
}

function openInvite(server) {
  invited = server;
  document.getElementById('bot-invite-title').textContent = server ? filled(said.bim_title_guild, { guild: server.name }) : said.bim_title;
  showDetailed(false);
  document.getElementById('bot-invite').showModal();
}

// --- What the member does ----------------------------------------------------

function goTab(tab) {
  if (tab === shownTab()) return;
  picked = tab;
  show();
  // The rows slide in again.
  const rows = one('servers-rows');
  rows.style.setProperty('animation', 'none');
  rows.getBoundingClientRect();
  rows.style.removeProperty('animation');
}

document.addEventListener('click', async (event) => {
  const { target } = event;
  const row = target.closest('[data-server]');
  const server = row && servers.find(({ id }) => id === row.dataset.server);
  if (target.closest('[data-cancels-adding]')) {
    stopWaiting();
    return show();
  }
  if (target.closest('[data-adds]') && server) {
    if (leavingFor !== server.id && awaited !== server.id) install(server.id);
    return undefined;
  }
  if (server?.botPresent) {
    event.preventDefault();
    // A click that follows a swipe opens nothing.
    if (Date.now() - swipedAt >= 350) open(server.id);
    return undefined;
  }
  const tab = target.closest('[data-tab]');
  if (tab) return goTab(tab.dataset.tab);
  const other = target.closest('[data-other-tab]');
  if (other) return other.dataset.otherTab ? goTab(other.dataset.otherTab) : load(true);
  if (target.closest('[data-refreshes]')) return load(true);
  if (target.closest('[data-invites]')) return openInvite(null);
  if (target.closest('[data-opens="server-search"]')) {
    one('servers-query').value = '';
    showResults();
    return one('servers-query').focus();
  }
  if (target.closest('[data-clears-query]')) {
    one('servers-query').value = '';
    showResults();
    return one('servers-query').focus();
  }
  if (target.closest('[data-shows-detailed]')) return showDetailed(true);
  if (target.closest('[data-hides-detailed]')) return showDetailed(false);
  const installs = target.closest('[data-installs]');
  if (installs) {
    document.getElementById('bot-invite').close();
    return install(invited?.id ?? null, installs.dataset.installs);
  }
  if (target.closest('[data-signs-out]')) {
    // Refused or not, the sign-in page tells where the member stands.
    await send('POST', '/api/auth/logout').catch(() => {});
    location.assign('/login');
  }
  return undefined;
});

one('knows-risks').addEventListener('change', ({ target }) => {
  document.querySelector('[data-installs="detailed"]').disabled = !target.checked;
});
one('servers-query').addEventListener('input', showResults);
one('servers-query').addEventListener('keydown', (event) => {
  if (event.key !== 'Enter') return;
  const [first] = showResults();
  if (!first) return;
  if (first.botPresent) open(first.id);
  else if (clientId && leavingFor !== first.id && awaited !== first.id) install(first.id);
});

// A swipe is only a shortcut on a touch screen: the tabs stay the way in.
const swiped = one('servers-swiped');
let from = null;
swiped.addEventListener('pointerdown', ({ clientX, clientY }) => { from = { x: clientX, y: clientY }; });
swiped.addEventListener('pointermove', ({ clientX, clientY }) => {
  if (!from) return;
  const dx = clientX - from.x;
  const dy = clientY - from.y;
  if (Math.abs(dx) < SWIPE || Math.abs(dx) < Math.abs(dy) * 1.1) return;
  from = null;
  swipedAt = Date.now();
  goTab(dx < 0 ? 'add' : 'with');
});
for (const end of ['pointerup', 'pointercancel']) swiped.addEventListener(end, () => { from = null; });

// Back from Discord: the page restored must not stay stuck.
addEventListener('pageshow', () => {
  leavingFor = null;
  show();
});

// The bot arriving on a server, or leaving it, is said to every page open: only
// the servers of the list matter here.
function follow() {
  const socket = new WebSocket(`${location.origin.replace(/^http/, 'ws')}/api/dashboard/ws`);
  let wasOpen = false;
  socket.addEventListener('open', () => { wasOpen = true; });
  socket.addEventListener('message', ({ data }) => {
    let told;
    try {
      told = JSON.parse(data);
    } catch {
      return;
    }
    if (told.type !== 'bot_guilds_changed' || typeof told.guildId !== 'string') return;
    if (awaited === told.guildId || servers.some(({ id }) => id === told.guildId)) sync();
  });
  socket.addEventListener('close', () => setTimeout(() => {
    follow();
    // What was said meanwhile is lost.
    if (wasOpen) sync();
  }, 5000));
}

fetch('/api/branding').then((response) => response.json()).then((branding) => { isWhiteLabel = branding?.isWhiteLabel === true; }).catch(() => {});
follow();
load();
