import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { localized } from '../../utils/i18n.js';

/**
 * Hôtel des ventes : un seul panneau, comme `/rpg`. Acheter, enchérir, retirer et mettre en
 * vente passent par ses boutons ; les anciennes sous-commandes obligeaient à retrouver un
 * objet par autocomplétion puis à en retaper le prix.
 */
const data = localized(new SlashCommandBuilder(), 'market_cmd');

export const marketCommand = { data } satisfies SlashCommandDefinition;
