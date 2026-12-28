// What the bot sees of the server: the template it would lay out, and what is there. And
// the forms sent to it.
import { defaultMapping, isSameMapping } from 'kotbo/onboarding-mapping';
import { setup, tell, wizard } from 'kotbo/onboarding-wizard';
import { onPage } from 'kotbo/page';
import { read } from 'kotbo/read';

const PATIENCE = 20_000;

/** Reads a route of the server, which asks the bot: given up after a while. */
export const readServer = (path) => read(`${setup.api}${path}`, { signal: AbortSignal.timeout(PATIENCE) });

/** Has htmx send `form`, one the server drew. Throws as `send` does: what is refused is
 * told by who asked, not by `swapped_forms.js`. */
export function sendForm(form) {
  // htmx sends none that left the page, and says nothing of it.
  if (!form.isConnected) return Promise.reject(new Error(`${form.getAttribute('hx-post')}: no longer on the page`));
  return new Promise((resolve, reject) => {
    const listening = new AbortController();
    const on = (type, act) => form.addEventListener(type, act, { signal: listening.signal });
    for (const type of ['htmx:responseError', 'htmx:sendError']) on(type, (event) => event.stopPropagation());
    on('htmx:afterRequest', ({ detail: { xhr } }) => {
      // `htmx:sendError` comes after it.
      setTimeout(() => listening.abort());
      const answer = answerOf(xhr);
      // htmx says nothing of one that leads to another page.
      if (xhr.status >= 200 && xhr.status < 400) resolve(answer);
      else reject(Object.assign(new Error(`${form.getAttribute('hx-post')}: ${xhr.status}`), { status: xhr.status, reason: answer?.error }));
    });
    form.requestSubmit();
  });
}

/** By form, the last time it was sent. */
const turns = new Map();

/** Fills the form `id`, one of the page rather than of a screen, and sends it once what
 * it is already sending has arrived. */
export function sendFilled(id, values) {
  const send = () => {
    const form = document.getElementById(id);
    for (const [name, value] of Object.entries(values)) form.elements[name].value = value;
    return sendForm(form);
  };
  const sent = (turns.get(id) ?? Promise.resolve()).catch(() => null).then(send);
  turns.set(id, sent);
  return sent;
}

function answerOf({ responseText }) {
  try {
    return JSON.parse(responseText);
  } catch {
    return null;
  }
}

let template = null;

export const server = {
  /** What `/server-template` answers; `null` until it is read. */
  get template() { return template; },
  /** What the structure step made: `{ roles, categories, channels, modules }`. */
  built: null,
  async refresh() {
    template = await readServer('/server-template');
    tell();
  },
};

/** The purpose of the server is chosen after the template is read, and decides which
 * elements are kept: what is proposed follows both. */
function propose() {
  if (!template) return;
  const mapping = defaultMapping(template, wizard.theme, wizard.mapping);
  if (!isSameMapping(mapping, wizard.mapping)) wizard.answer({ mapping });
}

onPage('[data-onboarding]', () => {
  template = server.built = null;
  wizard.follow(propose);
});
