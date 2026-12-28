// The texts of the page editor, as the `m` of the Svelte dashboard: `m.name()`
// or `m.name({ key: value })`. The page gives them all in `data-said`, and in
// `data-reasons` what to say for each code the bot refuses a write with.
import { onPage } from 'kotbo/page';

let said = {};
let reasons = {};
onPage('[data-editor]', ({ dataset }) => {
  said = JSON.parse(dataset.said);
  reasons = JSON.parse(dataset.reasons);
});

const filled = (text, values) => Object.entries(values ?? {}).reduce((filledSoFar, [key, value]) => filledSoFar.replaceAll(`{${key}}`, String(value)), text);

export const m = new Proxy({}, { get: (_, name) => (values) => filled(said[name] ?? String(name), values) });

/** The language dates are written in. */
export const dateLocale = () => document.documentElement.lang || undefined;

/** What to say of a refused write, as `siteErrorMessage`. */
export function siteErrorMessage(problem) {
  const known = reasons[problem?.reason] ?? reasons[problem?.code];
  if (known) return known.replace('{detail}', problem.params?.detail ?? '?');
  return problem?.explained ?? m.ste_err_generic();
}
