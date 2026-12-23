// "An agent is editing the site", as `AgentLockBanner.svelte`: follows the lock
// of the MCP agent by the site's live signals, asking again every 5 seconds
// without them (3 while the agent works, 30 once the socket is open), and
// leaves the tabs read-only meanwhile. Offers to interrupt the agent, then to
// allow it again.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const page = document.querySelector('[data-site]');
const banner = page.querySelector('[data-agent]');
const content = page.querySelector('[data-site-content]');
const { api, tab } = page.dataset;
const said = banner.dataset;
const title = banner.querySelector('[data-agent-title]');
const detail = banner.querySelector('[data-agent-detail]');
const interrupts = banner.querySelector('[data-agent-interrupts]');
const allows = banner.querySelector('[data-agent-allows]');

let agent = null;
let timer = null;
let isLive = false;

const time = (instant) => (instant ? new Date(instant).toLocaleTimeString(document.documentElement.lang || undefined, { timeStyle: 'short' }) : '');

function show() {
  const isActive = Boolean(agent?.active);
  banner.hidden = !isActive && !agent?.interrupted;
  banner.classList.toggle('is-active', isActive);
  interrupts.hidden = !isActive;
  allows.hidden = isActive || !agent?.interrupted || !('mayManage' in said);
  if (isActive) {
    title.textContent = said.active.replace('{key}', agent.keyName ?? 'MCP');
    const since = said.since.replace('{time}', time(agent.startedAt));
    detail.textContent = agent.activity ? `${agent.activity} · ${since}` : since;
  } else if (agent?.interrupted) {
    title.textContent = said.interrupted.replace('{name}', agent.interrupted.byName).replace('{time}', time(agent.interrupted.until));
    detail.textContent = '';
  }
  // The overview stays usable: it is where the agent is interrupted from.
  content.classList.toggle('is-locked', isActive);
  content.inert = isActive && tab !== 'apercu';
}

async function ask() {
  clearTimeout(timer);
  try {
    const response = await fetch(`${api}/agent`, { headers: { Accept: 'application/json' } });
    if (response.ok) agent = (await response.json()).agent;
  } catch {
    // Without an answer, the last known state stays.
  }
  show();
  timer = setTimeout(ask, isLive ? 30_000 : agent?.active ? 3000 : 5000);
}

async function write(path, done) {
  interrupts.disabled = allows.disabled = true;
  try {
    agent = (await send('POST', `${api}/agent/${path}`)).agent;
    show();
    notices.success(done);
  } catch (problem) {
    const reasons = JSON.parse(page.dataset.reasons);
    notices.error(reasons[problem.reason] ?? problem.explained ?? page.dataset.failed);
  } finally {
    interrupts.disabled = allows.disabled = false;
  }
}

interrupts.addEventListener('click', () => write('interrupt', said.interruptedToast));
allows.addEventListener('click', () => write('allow', said.allowedToast));

// The signals of the site: "this changed". What changed is read by the API.
let retries = 0;
let isLeaving = false;
function listen() {
  const address = `${location.origin.replace(/^http/i, 'ws')}/api/site/live/${encodeURIComponent(said.siteId)}`;
  const socket = new WebSocket(address);
  socket.addEventListener('message', (event) => {
    let data;
    try {
      data = JSON.parse(String(event.data));
    } catch {
      return;
    }
    if (data.type === 'site_live_ready') {
      retries = 0;
      isLive = true;
      socket.send(JSON.stringify({ type: 'subscribe', channels: ['agent'] }));
    } else if (data.type === 'site_signal' && data.channel === 'agent') {
      ask();
    }
  });
  socket.addEventListener('close', () => {
    isLive = false;
    if (isLeaving) return;
    setTimeout(listen, Math.min(60_000, 2000 * 2 ** retries));
    retries += 1;
  });
  addEventListener('pagehide', () => {
    isLeaving = true;
    socket.close();
  }, { once: true });
}

ask();
listen();
