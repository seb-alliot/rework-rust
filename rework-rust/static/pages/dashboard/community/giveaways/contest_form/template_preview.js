// The announcement of a template, unfolded in its line of the list.
import { draw, unfold } from '../announcement_preview.js';
import { bonusRoles, itemName, known } from '../known.js';

const MINUTE = 60_000;

export const templateOf = (id) => known.templates.find((template) => template.id === id) ?? null;

/** What a template would publish now: the look of the server under its own. */
export function showTemplate(button) {
  const holder = unfold(button);
  const template = templateOf(button.closest('[data-template]').dataset.template);
  if (!holder || !template) return;
  draw(holder, { ...known.config, ...template.styleOverrides }, {
    contest: {
      prize: template.prize,
      description: template.description ?? '',
      winnerCount: template.winnerCount,
      // No one joined yet: a template isn't a contest.
      participants: 0,
      coins: template.rpgCoins ?? 0,
      xp: template.rpgXp ?? 0,
      item: itemName(template.rpgItemId),
      needValidation: template.needValidation ?? false,
      endsAt: new Date(Date.now() + template.durationMinutes * MINUTE),
    },
    roles: template.ignoreBonuses ? [] : bonusRoles(known.config.bonusEntries),
    showsRoles: known.config.showBonusRoles,
  });
}
