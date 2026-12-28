// The member's servers: `pages/my_servers.html`. The list comes from Discord
// through `/api/user/servers`: those with the bot open their dashboard, the
// others have the button that adds it. The servers opened last come first.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { filled } from 'kotbo/public-look';
import { read, readOrNull } from 'kotbo/read';
import { send } from 'kotbo/send';
import { discordAddress, followInvitation, installAddress } from './bot_invitation.js';
import { followBotMoves } from './bot_moves.js';
import { byRecent, remember } from './recent_servers.js';
import { groupOf, rowOf } from './server_rows.js';

/** On a domain of its own, the bot's arrival is waited for here: 20 times, two minutes. */
const ASK_EVERY = 6000;
const MOST_TRIES = 20;
const SWIPE = 22;

onPage('.servers', (page, signal) => {
  const said = JSON.parse(page.dataset.said);
  const one = (name) => document.querySelector(`[data-${name}]`);

  let servers = [];
  let clientId = '';
  let isUnavailable = false;
  let isLoading = true;
  /** `with` or `add`; the first one that has servers until the member picks. */
  let picked = null;
  /** The server whose invitation is leaving, and the one waited for. */
  let leavingFor = null;
  let awaited = null;
  let asking;
  let isWhiteLabel = false;
  let swipedAt = 0;

  const equipped = () => byRecent(servers.filter((server) => server.botPresent));
  const missing = () => servers.filter((server) => !server.botPresent);
  const shownTab = () => picked ?? (equipped().length ? 'with' : 'add');

  function open(id) {
    remember(id);
    location.assign(`/dashboard/${id}`);
  }

  const drawnRow = (server, isFirst = false) => rowOf(server, said, {
    canAdd: Boolean(clientId),
    isAwaited: awaited === server.id,
    isLeaving: leavingFor === server.id,
    isFirst,
  });

  /** Without a search, the recent servers; else those that match, with the bot first. */
  function showResults() {
    const needle = one('servers-query').value.trim().toLowerCase();
    const found = needle ? servers.filter((server) => server.name.toLowerCase().includes(needle)) : equipped().slice(0, 4);
    const groups = needle
      ? [[said.srv_tab_with, found.filter((server) => server.botPresent)], [said.srv_tab_add, found.filter((server) => !server.botPresent)]]
      : [[said.srv_recent, found]];
    one('clears-query').hidden = !needle;
    one('servers-no-result').hidden = found.length > 0;
    one('servers-results').replaceChildren(...groups.filter(([, list]) => list.length).map(([title, list]) => groupOf(title, list.map((server) => drawnRow(server)))));
    return found;
  }

  function show() {
    if (signal.aborted) return;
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
    one('servers-rows').replaceChildren(...rows.map((server, place) => drawnRow(server, isFirstTime && place === 0)));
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
    const answer = await read(`/api/user/servers${refresh ? '?refresh=1' : ''}`, { signal });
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
    } catch ({ reason }) {
      if (signal.aborted) return;
      notices.error((typeof reason === 'string' && reason.trim()) || said.srv_list_unavailable);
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

  function install(id, rights = 'admin') {
    // Another Discord application, which doesn't come back: this tab waits for the bot.
    if (isWhiteLabel) {
      if (id) waitFor(id);
      window.open(discordAddress(clientId, rights, id), '_blank', 'noopener,noreferrer');
      return show();
    }
    leavingFor = id;
    show();
    return location.assign(installAddress(id, rights));
  }

  const openInvite = followInvitation(said, install);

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
    if (target.closest('[data-signs-out-anyway]')) {
      // Refused or not, the sign-in page tells where the member stands.
      await send('POST', '/api/auth/logout').catch(() => {});
      location.assign('/login');
    }
    return undefined;
  }, { signal });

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
  }, { signal });

  signal.addEventListener('abort', stopWaiting, { once: true });
  readOrNull('/api/branding').then((branding) => { isWhiteLabel = branding?.isWhiteLabel === true; });
  // Only the servers of the list matter here.
  followBotMoves({
    onMove: (id) => { if (awaited === id || servers.some((server) => server.id === id)) sync(); },
    onReturn: sync,
  }, signal);
  load();
});
