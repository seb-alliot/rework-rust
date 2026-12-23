// `/support/{guild_id}` and `/support/track/{token}` (`pages/support.html`):
// opens a ticket without Discord, then follows it and answers the staff.
import { send } from 'kotbo/send';
import { readMarkdown } from 'kotbo/markdown';
import { filled, made, openShell } from 'kotbo/public-look';

const root = document.querySelector('[data-support]');
const said = JSON.parse(root.dataset.said);
const lang = document.documentElement.lang;
const part = (name, within = root) => within.querySelector(`[data-support-${name}]`);
const state = (name) => root.querySelector(`[data-support-state="${name}"]`);
const isTracking = root.dataset.mode === 'track';
const key = encodeURIComponent(root.dataset.key);

const STATUSES = {
  PENDING: said.e1_tickets_status_pending,
  OPEN: said.e1_tickets_status_open,
  CLAIMED: said.e1_tickets_status_claimed,
  CLOSED: said.e1_tickets_status_closed,
  ARCHIVED: said.e1_tickets_status_archived,
  REJECTED: said.e1_tickets_status_rejected,
};

/** The server's own words are French: shown to who reads French only. */
const reasonOf = (error, fallback) => (lang === 'fr' && error?.reason) || fallback;

function tell(callout, why) {
  callout.querySelector('.callout__text').textContent = why;
  callout.hidden = !why;
}

async function read(address) {
  const response = await fetch(address, { headers: { Accept: 'application/json' } });
  const answer = await response.json();
  if (!response.ok) throw Object.assign(new Error(String(response.status)), { reason: answer?.error });
  return answer;
}

/** Sends `form` once at a time; its button waits meanwhile. */
function sending(form, work) {
  const button = form.querySelector('[type="submit"]');
  form.addEventListener('submit', async (event) => {
    event.preventDefault();
    if (button.disabled) return;
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    try {
      await work();
    } finally {
      button.disabled = false;
      button.removeAttribute('aria-busy');
    }
  });
}

function framed(server) {
  part('bare').hidden = true;
  part('framed').hidden = false;
  return openShell(root.querySelector('[data-public-shell]'), server);
}

function line(message) {
  return made('div', { class: message.isStaff ? 'support-thread__staff' : '' },
    made('header', {}, made('b', {}, `${message.authorName} ${message.isStaff ? '· Staff' : ''}`), made('span', {}, new Date(message.createdAt).toLocaleString(lang))),
    made('p', {}, message.content));
}

function track(ticket) {
  const shown = state('track');
  part('reason').textContent = ticket.reason;
  part('status').textContent = STATUSES[ticket.status] ?? ticket.status;
  part('messages').replaceChildren(...(ticket.messages ?? []).map(line));
  shown.hidden = false;

  const form = part('reply');
  const content = form.querySelector('textarea');
  const refusal = part('refusal', shown);
  sending(form, async () => {
    const text = content.value.trim();
    if (!text) return;
    tell(refusal, '');
    try {
      const answer = await send('POST', `/api/public/tickets/track/${key}/reply`, { content: text });
      part('messages').append(line(answer.message));
      content.value = '';
    } catch (error) {
      tell(refusal, reasonOf(error, said.pub_ticket_reply_failed));
    }
  });
  return framed({ serverId: ticket.guildId, guildName: ticket.guildName, subtitle: root.dataset.trackTitle });
}

function created(answer, hasEmail) {
  const address = `/support/track/${encodeURIComponent(answer.trackingToken)}`;
  const link = `${window.location.origin}${address}`;
  part('created').textContent = filled(said.pub_ticket_created, { id: String(answer.ticketId).slice(-6) });
  part('link').textContent = link;
  part('follows').href = address;
  part('no-email').hidden = hasEmail;
  const copies = part('copies');
  copies.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(link);
      copies.textContent = said.pwp_copied;
      setTimeout(() => { copies.textContent = said.common_copy; }, 2000);
    } catch {
      // No clipboard: the link stays shown, to be selected.
    }
  });
  state('new').hidden = true;
  state('created').hidden = false;
}

function desk(info) {
  const shown = state('new');
  if (info.description) {
    const intro = part('intro');
    intro.textContent = info.description;
    readMarkdown(intro);
    intro.hidden = false;
  }
  part('closed').hidden = info.enabled;
  part('open').hidden = !info.enabled;
  const kinds = info.ticketTypes ?? [];
  part('kinds').hidden = kinds.length === 0;
  part('kinds').querySelector('select').replaceChildren(...kinds.map((kind) => made('option', { value: kind.id }, kind.name)));
  shown.hidden = false;

  const form = part('form');
  const refusal = part('refusal', shown);
  sending(form, async () => {
    const field = (name) => form.elements[name].value.trim();
    tell(refusal, '');
    try {
      const answer = await send('POST', `/api/public/tickets/${encodeURIComponent(info.guildId)}`, {
        name: field('name'),
        email: field('email') || undefined,
        discordId: field('discordId') || undefined,
        ticketTypeId: form.elements.ticketTypeId.value || undefined,
        subject: field('subject'),
        description: field('description'),
      });
      created(answer, Boolean(field('email')));
    } catch (error) {
      tell(refusal, reasonOf(error, said.pub_ticket_create_failed));
    }
  });
  return framed({ serverId: info.guildId, guildName: info.guildName, guildIcon: info.iconUrl, subtitle: info.title });
}

try {
  if (isTracking) await track((await read(`/api/public/tickets/track/${key}`)).ticket);
  else await desk(await read(`/api/public/tickets/${key}/info`));
} catch (error) {
  part('framed').hidden = true;
  part('bare').hidden = false;
  tell(part('failure'), reasonOf(error, said.pub_ticket_load_failed) || said.pub_ticket_not_found);
} finally {
  part('loading').hidden = true;
}
