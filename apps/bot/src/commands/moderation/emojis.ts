/**
 * `/emojis info` : fiche d'un emoji (Unicode, de ce serveur ou d'un autre).
 * `/emojis roles` : choisir les rôles qui peuvent utiliser un emoji du serveur.
 */
import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { localized, localizedChoice } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'fi_emojis')
  .setContexts(0)
  .addSubcommand((sub) =>
    localized(sub, 'fi_emojis_info')
      .addStringOption((o) => localized(o, 'fi_emojis_info_opt').setRequired(true)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'fi_emojis_roles')
      .addStringOption((o) => localized(o, 'fi_emojis_roles_opt').setRequired(true))
      .addStringOption((o) =>
        localized(o, 'fi_emojis_roles_mode_opt').addChoices(
          localizedChoice('fi_emojis_choice_allow', 'allow'),
          localizedChoice('fi_emojis_choice_except', 'except'),
        ),
      ),
  );

export const emojisCommand = { data } satisfies SlashCommandDefinition;
