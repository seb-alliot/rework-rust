// The tickets of the member, in their space: their list, and the conversation of the
// one opened, under it.
import { made } from 'kotbo/public-look';
import { read } from 'kotbo/read';
import { send } from 'kotbo/send';
import { LANGUAGE } from './page_parts.js';

const TICKETS = '/api/user/me/tickets';

export function showTickets({ said, one, say }) {
  const statusOf = (status) => said[`e1_tickets_status_${String(status).toLowerCase()}`] ?? status;
  /** The id of the ticket shown under the list, and the one last asked. */
  let shownTicket = null;
  let askedTicket = null;

  function markTicket(id) {
    shownTicket = id;
    one('ticket').hidden = id === null;
    for (const button of one('tickets-list').children) button.setAttribute('aria-expanded', String(button.dataset.id === id));
  }

  const messageOf = ({ isStaff, authorName, createdAt, content }) => made(
    'div',
    { class: `me-ticket__message${isStaff ? ' me-ticket__message--staff' : ''}` },
    made('div', {}, made('b', {}, authorName), made('span', {}, new Date(createdAt).toLocaleString(LANGUAGE))),
    made('p', {}, content),
  );

  async function openTicket(id) {
    // A second click on the open one closes it.
    if (shownTicket === id) {
      askedTicket = null;
      markTicket(null);
      return;
    }
    askedTicket = id;
    one('ticket-reply').reset();
    try {
      const { ticket } = await read(`${TICKETS}/${encodeURIComponent(id)}`);
      // Another one was asked meanwhile.
      if (askedTicket !== id) return;
      one('ticket-reason').textContent = ticket.reason;
      one('ticket-messages').replaceChildren(...(ticket.messages ?? []).map(messageOf));
      markTicket(id);
    } catch {
      say(said.common_error, true);
    }
  }

  async function load() {
    let tickets = [];
    try {
      tickets = (await read(TICKETS)).tickets ?? [];
    } catch {
      // Shown as none, as before.
    }
    one('tickets-loading').hidden = true;
    one('tickets-empty').hidden = tickets.length > 0;
    one('tickets-list').hidden = !tickets.length;
    one('tickets-list').replaceChildren(...tickets.map((ticket) => made(
      'button',
      { type: 'button', data: { id: ticket.id }, 'aria-expanded': 'false', onclick: () => openTicket(ticket.id) },
      made(
        'span',
        { class: 'me-tickets__what' },
        made('b', {}, ticket.reason),
        made('small', {}, `${ticket.guildName} · ${new Date(ticket.createdAt).toLocaleDateString(LANGUAGE)}`),
      ),
      made('span', { class: 'me-tickets__status' }, statusOf(ticket.status)),
    )));
  }

  one('ticket-close').addEventListener('click', () => {
    askedTicket = null;
    markTicket(null);
  });
  one('ticket-reply').addEventListener('submit', async (event) => {
    event.preventDefault();
    const form = event.currentTarget;
    const id = shownTicket;
    const content = form.elements.content.value.trim();
    const button = form.querySelector('button');
    if (!id || !content || button.disabled) return;
    button.disabled = true;
    try {
      const answer = await send('POST', `${TICKETS}/${encodeURIComponent(id)}/reply`, { content });
      if (shownTicket === id) {
        one('ticket-messages').append(messageOf(answer.message));
        form.reset();
      }
      say(said.toast_reply_sent);
    } catch {
      say(said.common_error, true);
    } finally {
      button.disabled = false;
    }
  });

  load();
}
