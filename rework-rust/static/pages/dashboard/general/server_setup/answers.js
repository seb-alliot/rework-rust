// What the bot answers to the forms of the setup, and what is said of it.
import { notices } from 'kotbo/notices';

/** What the member has to read and may follow. */
const LONG_NOTICE = 12_000;

export const filled = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => values[key] ?? whole);

const namesOf = (items, isCreated) => items.filter(({ created }) => created === isCreated).map(({ name }) => name).join(', ') || '-';
const warn = (texts, warnings) => {
  for (const warning of warnings ?? []) notices.error(`${texts.st_warnings_title} · ${warning}`);
};

/** What the bot answers to the form `id`, filled with `values`. Its refusal too: a setup
    that stopped says in it what it had made. */
export function ask(id, values) {
  const form = document.getElementById(id);
  for (const [name, value] of Object.entries(values)) form.elements[name].value = value;
  return new Promise((settle) => {
    form.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
      let answer;
      try {
        answer = JSON.parse(xhr.responseText);
      } catch {
        answer = {};
      }
      settle({ ...answer, isDone: Boolean(successful) });
    }, { once: true });
    form.requestSubmit();
  });
}

/** `offers`: the page of the plans. */
export function tellDone({ items, modules, preparedModules, panelSent, warnings }, texts, moduleNames, offers) {
  notices.success(texts.st_success);
  notices.success(filled(texts.st_success_detail, { created: namesOf(items, true), reused: namesOf(items, false) }));
  const named = (ids) => ids.map((id) => moduleNames[id] ?? id).join(', ');
  if (modules?.length) notices.success(filled(texts.st_success_modules, { modules: named(modules) }));
  // Set, but waiting for a plan: nothing failed, nothing is to do again.
  if (preparedModules?.length) {
    notices.info(filled(texts.st_prepared_modules_info, { count: preparedModules.length, names: named(preparedModules) }), {
      time: LONG_NOTICE,
      link: { href: offers, textContent: texts.st_prepared_modules_cta },
    });
  }
  if (panelSent) notices.success(texts.st_panel_sent);
  warn(texts, warnings);
}

export function tellRefused({ error, items = [], warnings }, texts) {
  notices.error(error ?? texts.st_err_apply);
  if (items.length) notices.error(filled(texts.st_partial_detail, { created: namesOf(items, true), reused: namesOf(items, false) }));
  warn(texts, warnings);
}

/** The panels already published, written again in the language of the server. */
export function tellLanguage({ isDone, rerender, error }, texts) {
  if (!isDone) notices.error(typeof error === 'string' ? error : document.body.dataset.saveFailed);
  else if (rerender?.failed) notices.error(filled(texts.home_botlanguage_panels_failed, { n: rerender.failed }));
  else if (rerender?.updated) notices.success(filled(texts.home_botlanguage_panels_updated, { n: rerender.updated }));
}
