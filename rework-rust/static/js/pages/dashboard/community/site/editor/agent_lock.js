// "An agent is editing the site", as `AgentLockBanner.svelte`: follows the lock
// of the MCP agent by the site's live signals (asking again every 5 seconds
// without them, 3 while the agent works, 30 once the socket is open) and tells
// the page, which turns read-only. Offers to interrupt the agent, then to allow
// it again.
import { allowSiteAgent, fetchSiteAgent, interruptSiteAgent, subscribeSiteSignals } from './site_api.js';
import { toast } from './notices.js';
import { dateLocale, m, siteErrorMessage } from './texts.js';

const time = (instant) => (instant ? new Date(instant).toLocaleTimeString(dateLocale(), { timeStyle: 'short' }) : '');

/** `onChange(locked)` each time the lock is read; the answer's `refresh()` reads it now.
 * It ends with `signal`. */
export function followAgent({ siteId, canManage, onChange, signal }) {
  const banner = document.querySelector('[data-agent-lock]');
  const title = banner.querySelector('[data-agent-title]');
  const detail = banner.querySelector('[data-agent-detail]');
  const interrupts = banner.querySelector('[data-agent-interrupts]');
  const allows = banner.querySelector('[data-agent-allows]');
  let agent = null;
  let timer = null;
  let liveConnected = false;

  function show() {
    const isActive = Boolean(agent?.active);
    banner.hidden = !isActive && !agent?.interrupted;
    banner.classList.toggle('is-active', isActive);
    interrupts.hidden = !isActive;
    allows.hidden = isActive || !agent?.interrupted || !canManage;
    if (isActive) {
      title.textContent = m.ste_agent_active_title({ key: agent.keyName ?? 'MCP' });
      const since = m.ste_agent_active_since({ time: time(agent.startedAt) });
      detail.textContent = agent.activity ? `${agent.activity} · ${since}` : since;
    } else if (agent?.interrupted) {
      title.textContent = m.ste_agent_interrupted({ name: agent.interrupted.byName, time: time(agent.interrupted.until) });
      detail.textContent = '';
    }
  }

  async function poll() {
    try {
      agent = (await fetchSiteAgent()).agent;
      if (signal.aborted) return;
      onChange?.(agent.active);
    } catch {
      // Without an answer, the last known state stays.
    }
    if (signal.aborted) return;
    show();
    timer = setTimeout(poll, liveConnected ? 30_000 : agent?.active ? 3000 : 5000);
  }

  /** Read again at once, after the API refused a write for instance. */
  function refresh() {
    if (timer) clearTimeout(timer);
    if (!signal.aborted) poll();
  }

  async function write(ask, done, unlocks) {
    interrupts.disabled = allows.disabled = true;
    try {
      agent = (await ask()).agent;
      if (unlocks) onChange?.(false);
      show();
      toast.success(done);
    } catch (problem) {
      toast.error(siteErrorMessage(problem));
    } finally {
      interrupts.disabled = allows.disabled = false;
    }
  }

  interrupts.addEventListener('click', () => write(interruptSiteAgent, m.ste_agent_interrupted_toast(), true));
  allows.addEventListener('click', () => write(allowSiteAgent, m.ste_agent_allowed_toast(), false));

  poll();
  signal.addEventListener('abort', () => clearTimeout(timer), { once: true });
  if (siteId) {
    const live = subscribeSiteSignals(siteId, ['agent'], (channel) => {
      if (channel === 'agent') refresh();
    }, (connected) => (liveConnected = connected));
    addEventListener('pagehide', () => live.close(), { once: true, signal });
    signal.addEventListener('abort', () => live.close(), { once: true });
  }
  return { refresh };
}
