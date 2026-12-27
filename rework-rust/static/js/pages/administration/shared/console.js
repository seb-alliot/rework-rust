// The frame of the console (`layouts/administration.html`): the health of the bot
// beside the pages, the dates of the parts read again, and the buttons
// `data-rereads` that read them.
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';

const REFRESH = 30_000;
/** What was read last, for the next page not to ask again. */
const KEPT_KEY = 'kotbo_console_health';
const FULL_MEMORY = 85;
const SLOW_PING = 250;
const said = JSON.parse(document.body.dataset.healthSaid);

const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name]);

/** `tone`: `ok`, `warn` or `bad`. */
function judged({ online, count, ping, heap }) {
  const off = count - online;
  if (off > 0) return { tone: 'bad', label: filled(off === 1 ? said.cns_health_shard_off : said.cns_health_shards_off, { n: off }) };
  if (heap > FULL_MEMORY) return { tone: 'warn', label: filled(said.cns_health_memory, { n: heap }) };
  if (ping > SLOW_PING) return { tone: 'warn', label: filled(said.cns_health_latency, { n: ping }) };
  return { tone: 'ok', label: said.cns_health_ok };
}

function tell({ tone, label }, health) {
  for (const dot of document.querySelectorAll('[data-health-dot]')) {
    dot.dataset.tone = tone;
    dot.title = label;
  }
  document.querySelector('[data-health-label]').textContent = label;
  const detail = document.querySelector('[data-health-detail]');
  if (health) detail.textContent = filled(said.cns_health_detail, health);
  detail.hidden = !detail.textContent;
}

async function readHealth() {
  try {
    const response = await fetch('/api/admin/stats');
    if (!response.ok) throw new Error(`/api/admin/stats: ${response.status}`);
    const { onlineShardCount: online = 0, shardCount: count = 0, averageShardPing: ping = 0, memoryUsage = {} } = await response.json();
    const { heapUsed = 0, heapTotal = 0, rss = 0 } = memoryUsage;
    // Bun counts in `heapUsed` memory that isn't in `heapTotal`: above it, the share means nothing.
    const heap = heapTotal > 0 && heapUsed <= heapTotal ? Math.round((heapUsed / heapTotal) * 100) : 0;
    // A bot Discord hasn't answered yet says -1.
    const health = { online, count, ping: ping < 0 ? '–' : ping, heap, memory: Math.round(rss / 1024 / 1024) };
    sessionStorage.setItem(KEPT_KEY, JSON.stringify({ at: Date.now(), health }));
    tell(judged(health), health);
  } catch {
    // What was known of it stays under what is said.
    tell({ tone: 'bad', label: said.cns_health_unreachable });
  }
}

const { at = 0, health } = JSON.parse(sessionStorage.getItem(KEPT_KEY) ?? '{}');
if (health) tell(judged(health), health);
if (Date.now() - at > REFRESH) readHealth();
setInterval(() => document.hidden || readHealth(), REFRESH);

document.addEventListener('kotbo:replaced', ({ target }) => writeDates(target));
document.addEventListener('click', async ({ target }) => {
  const button = target.closest('[data-rereads]');
  if (!button) return;
  button.disabled = true;
  await show();
  button.disabled = false;
});
