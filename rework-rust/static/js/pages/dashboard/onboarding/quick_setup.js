// What a step and the express setup both write: one place says what a level of
// moderation or a greeting is. `setup.quickSetup` is `quick_setup.rs`.
import { send } from 'kotbo/send';
import { saveInBackground } from 'kotbo/onboarding-saves';
import { read, server } from 'kotbo/onboarding-server';
import { setup, wizard } from 'kotbo/onboarding-wizard';

const { quickSetup, said } = setup;

export async function saveModeration(level) {
  const chosen = quickSetup.moderation[level];
  if (!chosen) throw Object.assign(new Error(`the level ${level}`), { reason: said.onb_moderation_unknown_level });
  await send('PATCH', `${setup.api}/automod`, chosen.filters);
  await send('PATCH', `${setup.api}/raid-protection`, chosen.raid);
}

export const saveGreeting = (message) => send('PATCH', `${setup.api}/announcement`, { welcomeEnabled: true, welcomeMessage: message });

/** The greeting to start from: the server's own, else ours in its language. */
export async function greetingToOffer() {
  const { config } = await read('/announcement');
  const written = config?.welcomeMessage;
  if (written && !quickSetup.untouchedGreetings.includes(written)) return written;
  return quickSetup.greeting[server.template.locale] ?? quickSetup.greeting.fr;
}

/** What the express setup settles without a screen. Nobody would get the greeting
 * without the structure: it has no channel then. */
export function applyExpress() {
  if (!wizard.isDone('moderation')) {
    saveInBackground('moderation', () => saveModeration('standard'), said.onb_moderation_save_failed);
  }
  if (wizard.isDone('structure') && !wizard.isDone('greeting')) {
    saveInBackground('greeting', async () => saveGreeting(await greetingToOffer()), said.onb_greeting_save_failed);
  }
}
