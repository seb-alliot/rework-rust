/**
 * `/bump-ping` - choix individuel d'être mentionné, ou non, par le rappel de bump.
 *
 * Le rappel part toujours ; la commande ne décide que de la notification du
 * dernier bumpeur (voir `processDueBumpReminders`). Le choix est stocké sur le
 * `MemberProfile`, donc propre au serveur. Réponse éphémère : c'est un réglage
 * personnel, il n'a rien à faire dans le salon.
 */

import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, SlashCommandSubcommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const disableSub = localized(new SlashCommandSubcommandBuilder(), 'bumpping_disable');
const enableSub = localized(new SlashCommandSubcommandBuilder(), 'bumpping_enable');

const data = localized(new SlashCommandBuilder(), 'bumpping')
  .addSubcommand(disableSub)
  .addSubcommand(enableSub);

export const bumpPingCommand = { data, } satisfies SlashCommandDefinition;
