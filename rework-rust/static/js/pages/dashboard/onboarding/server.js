// What the bot sees of the server: the template it would lay out, and what is there.
import { defaultMapping, isSameMapping } from 'kotbo/onboarding-mapping';
import { setup, tell, wizard } from 'kotbo/onboarding-wizard';

const PATIENCE = 20_000;

/** Reads a route of the server. Throws as `send` does, with the `status` too. */
export async function read(path) {
  const response = await fetch(`${setup.api}${path}`, { signal: AbortSignal.timeout(PATIENCE) });
  const answer = await response.json().catch(() => null);
  if (!response.ok || !answer) {
    throw Object.assign(new Error(`GET ${path}: ${response.status}`), { status: response.status, reason: answer?.error });
  }
  return answer;
}

let template = null;

export const server = {
  /** What `/server-template` answers; `null` until it is read. */
  get template() { return template; },
  /** What the structure step made: `{ roles, categories, channels, modules }`. */
  built: null,
  async refresh() {
    template = await read('/server-template');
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

wizard.follow(propose);
