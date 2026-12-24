// "An agent is editing the site", as `AgentLockBanner.svelte`: follows the lock
// of the MCP agent by the site's live signals, asking again every 5 seconds
// without them (3 while the agent works, 30 once the socket is open), and
// leaves the tabs read-only meanwhile. Its buttons interrupt the agent, then
// allow it again. The banner stays when the tabs change (`hx-preserve`).
let banner = null;
let agent = null;
let timer = null;
let socket = null;
let retries = 0;

const pageOf = () => document.querySelector('[data-site]');

const time = (instant) => (instant ? new Date(instant).toLocaleTimeString(document.documentElement.lang || undefined, { timeStyle: 'short', timeZone: banner.dataset.zone }) : '');

function show() {
  const said = banner.dataset;
  const title = banner.querySelector('[data-agent-title]');
  const detail = banner.querySelector('[data-agent-detail]');
  const isActive = Boolean(agent?.active);
  banner.hidden = !isActive && !agent?.interrupted;
  banner.classList.toggle('is-active', isActive);
  banner.querySelector('[data-agent-interrupts]').hidden = !isActive;
  banner.querySelector('[data-agent-allows]').hidden = isActive || !agent?.interrupted || !('mayManage' in said);
  if (isActive) {
    title.textContent = said.active.replace('{key}', agent.keyName ?? 'MCP');
    const since = said.since.replace('{time}', time(agent.startedAt));
    detail.textContent = agent.activity ? `${agent.activity} · ${since}` : since;
  } else if (agent?.interrupted) {
    title.textContent = said.interrupted.replace('{name}', agent.interrupted.byName).replace('{time}', time(agent.interrupted.until));
    detail.textContent = '';
  }
  // The overview stays usable: it is where the agent is interrupted from.
  const page = pageOf();
  const content = page.querySelector('[data-site-content]');
  content.classList.toggle('is-locked', isActive);
  content.inert = isActive && page.dataset.tab !== 'apercu';
}

async function ask() {
  clearTimeout(timer);
  const asking = banner;
  try {
    const response = await fetch(`${pageOf().dataset.api}/agent`, { headers: { Accept: 'application/json' } });
    if (response.ok) agent = (await response.json()).agent;
  } catch {
    // Without an answer, the last known state stays.
  }
  // The site was deleted, or made again, meanwhile.
  if (!asking || asking !== banner) return;
  show();
  clearTimeout(timer);
  const isLive = socket?.isReady;
  timer = setTimeout(ask, isLive ? 30_000 : agent?.active ? 3000 : 5000);
}

// The signals of the site: "this changed". What changed is read by the API.
function listen() {
  const opened = new WebSocket(`${location.origin.replace(/^http/i, 'ws')}/api/site/live/${encodeURIComponent(banner.dataset.siteId)}`);
  socket = opened;
  opened.addEventListener('message', (event) => {
    let data;
    try {
      data = JSON.parse(String(event.data));
    } catch {
      return;
    }
    if (data.type === 'site_live_ready') {
      retries = 0;
      opened.isReady = true;
      opened.send(JSON.stringify({ type: 'subscribe', channels: ['agent'] }));
    } else if (data.type === 'site_signal' && data.channel === 'agent' && socket === opened) {
      ask();
    }
  });
  opened.addEventListener('close', () => {
    opened.isReady = false;
    if (socket !== opened) return;
    setTimeout(() => { if (socket === opened) listen(); }, Math.min(60_000, 2000 * 2 ** retries));
    retries += 1;
  });
}

function stop() {
  clearTimeout(timer);
  const closing = socket;
  socket = null;
  closing?.close();
  agent = null;
}

function connect() {
  const found = document.querySelector('[data-agent]');
  if (found !== banner) {
    stop();
    banner = found;
    if (!banner) return;
    ask();
    listen();
  } else if (banner) show();
}

// Interrupted, or allowed again: the bot says where the agent is.
document.addEventListener('htmx:afterRequest', ({ target }) => {
  if (target.id === 'st-agent-deeds') ask();
});
document.addEventListener('kotbo:replaced', connect);
addEventListener('pagehide', stop, { once: true });
connect();
