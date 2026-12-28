// What a step and the express setup both write, with the forms of the page itself: a
// step that saves in the background has left it by then.
import { saveInBackground } from 'kotbo/onboarding-saves';
import { sendFilled } from 'kotbo/onboarding-server';
import { setup, wizard } from 'kotbo/onboarding-wizard';

export const saveModeration = (level) => sendFilled('onboarding-moderation', { preset: level });

/** Without a `message`, the server saves the one it offers. */
export const saveGreeting = (message = '') => sendFilled('onboarding-greeting', { message });

/** What the express setup settles without a screen, once its last step (`checkout`)
 * opens. Nobody would get the greeting
 * without the structure: it has no channel then. */
export function applyExpress() {
  const { said } = setup;
  if (!wizard.isDone('moderation')) {
    saveInBackground('moderation', () => saveModeration('standard'), said.onb_moderation_save_failed);
  }
  if (wizard.isDone('structure') && !wizard.isDone('greeting')) {
    saveInBackground('greeting', () => saveGreeting(), said.onb_greeting_save_failed);
  }
}
