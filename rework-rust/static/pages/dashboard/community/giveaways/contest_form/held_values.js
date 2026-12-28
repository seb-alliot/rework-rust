// What the window of a contest is filled with: nothing yet, or what a template holds.
import * as conditions from '../conditions.js';
import { awaitsPrize, known, lookFrom } from '../known.js';

const EMPTY = {
  name: '', prize: '', description: '', winnerCount: 1, durationValue: 1, durationUnit: 'hours', endMode: 'duration', endsAt: '',
  channelId: null, ignoreBonuses: false, needValidation: false, conditions: [], createDiscordEvent: false, lookSource: 'plain',
  useRewards: false, rpgXp: 0, rpgCoins: 0, rpgItemId: null,
};

/** Minutes back in the unit they read best in. */
export function split(minutes) {
  if (minutes % 1440 === 0) return { durationValue: minutes / 1440, durationUnit: 'days' };
  if (minutes % 60 === 0) return { durationValue: minutes / 60, durationUnit: 'hours' };
  return { durationValue: minutes, durationUnit: 'minutes' };
}

/** The fields a saved template holds. */
export function fromTemplate(template) {
  return {
    name: template.name,
    // The prize a template waits with isn't one: copied, it would have to be
    // erased before writing.
    prize: awaitsPrize(template) ? '' : template.prize,
    description: template.description ?? '',
    winnerCount: template.winnerCount,
    ...split(template.durationMinutes),
    endMode: 'duration',
    endsAt: '',
    channelId: template.channelId ?? null,
    ignoreBonuses: template.ignoreBonuses ?? false,
    needValidation: template.needValidation ?? false,
    // A template without conditions of its own follows the rules of the server.
    conditions: template.conditions ?? conditions.ofTheServer(known.config),
    createDiscordEvent: template.createDiscordEvent ?? false,
    lookSource: lookFrom(template),
    useRewards: (template.rpgXp ?? 0) > 0 || (template.rpgCoins ?? 0) > 0 || Boolean(template.rpgItemId),
    rpgXp: template.rpgXp ?? 0,
    rpgCoins: template.rpgCoins ?? 0,
    rpgItemId: template.rpgItemId ?? null,
  };
}

export const blank = () => ({ ...EMPTY, conditions: conditions.ofTheServer(known.config) });
