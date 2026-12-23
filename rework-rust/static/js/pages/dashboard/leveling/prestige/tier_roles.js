// The roles of the tiers: `components/prestige/tier_roles.html`. Each link is
// written as it is picked, and the pass that gives the roles is followed while it
// runs. The part is read again after each change: nothing is kept from it.
import { show } from 'kotbo/live-parts';
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const WAIT = 3000;
const part = () => document.getElementById('tier-roles');
const box = () => part().querySelector('[data-sync]');
const said = () => JSON.parse(part().dataset.said);
const number = (value) => value.toLocaleString(document.documentElement.lang);
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name] ?? '');
const address = (rest = '') => `${part().dataset.api}/tier-roles${rest}`;
const again = () => show(location.href, { isAsked: false });

async function link(tier, role) {
  try {
    if (role) await send('PUT', address(`/${encodeURIComponent(tier)}`), { roleId: role });
    else await send('DELETE', address(`/${encodeURIComponent(tier)}`));
  } catch {
    notices.error(said().prg_save_error);
  }
  again();
}

document.addEventListener('change', ({ target }) => {
  if (target.matches?.('#tier-roles select[data-tier]')) link(target.dataset.tier, target.value);
});

let status;
let timer;

function draw() {
  const place = box();
  if (!place) return;
  const [progress, stops, starts] = ['progress', 'stops', 'starts'].map((name) => place.querySelector(`[data-sync-${name}]`));
  progress.hidden = !status.running;
  progress.textContent = filled(said().prg_roles_sync_progress, { done: number(status.done), total: number(status.pending) });
  stops.hidden = !status.running;
  starts.hidden = status.running;
}

/** What a pass that went to its end did: Discord may have refused some. */
function report({ pending, done, updated, failed }) {
  if (pending === 0 || done < pending) return;
  if (failed > 0) notices.error(filled(said().prg_roles_sync_finished_partial, { updated: number(updated), failed: number(failed) }));
  else notices.success(filled(said().prg_roles_sync_finished, { updated: number(updated) }));
}

function watch() {
  if (timer) return;
  timer = setInterval(async () => {
    const answer = await fetch(address('/sync')).then((response) => (response.ok ? response.json() : null)).catch(() => null);
    if (answer) status = answer;
    draw();
    if (status.running) return;
    clearInterval(timer);
    timer = null;
    report(status);
  }, WAIT);
}

function follow() {
  const place = box();
  if (!place) return;
  // The page may be behind what was asked meanwhile.
  if (!status?.running) status = JSON.parse(place.dataset.sync);
  draw();
  if (status.running) watch();
}
document.addEventListener('kotbo:replaced', ({ target }) => {
  if (target.id === 'tier-roles') follow();
});
follow();

async function start(button) {
  if (button.dataset.asks && !await asks(button.dataset.asks, { confirmLabel: button.textContent.trim(), tone: 'warning' })) return;
  button.disabled = true;
  const answer = await send('POST', address('/sync'), {}).catch(() => null);
  button.disabled = false;
  if (!answer || (answer.error && !answer.started)) {
    const reasons = JSON.parse(part().dataset.reasons);
    return notices.error(reasons[answer?.error] ?? said().prg_roles_err_failed);
  }
  status = { pending: answer.pending ?? 0, done: answer.done ?? 0, updated: answer.updated ?? 0, failed: answer.failed ?? 0, running: true };
  draw();
  watch();
  notices.success(said().prg_roles_sync_started);
}

async function stop() {
  const answer = await send('POST', address('/sync'), { stop: true }).catch(() => null);
  if (answer) status = answer;
  draw();
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest?.('#tier-roles button');
  if (!button) return;
  if (button.dataset.unlinks) link(button.dataset.unlinks, '');
  else if (button.dataset.syncStarts !== undefined) start(button);
  else if (button.dataset.syncStops !== undefined) stop();
});
