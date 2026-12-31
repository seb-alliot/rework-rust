import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c4_seasons');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub.setName('list')
      .setDescription(m.c4_seasons_list_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_seasons_list_desc({}, { locale: 'fr' }) }))
  .addSubcommand((sub) =>
    sub.setName('current')
      .setDescription(m.c4_seasons_current_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_seasons_current_desc({}, { locale: 'fr' }) }))
  .addSubcommand((sub) =>
    sub.setName('leaderboard')
      .setDescription(m.c4_seasons_leaderboard_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_seasons_leaderboard_desc({}, { locale: 'fr' }) })
      .addStringOption((opt) => opt.setName('saison').setDescription(m.c4_seasons_opt_saison({}, { locale: 'en' })).setDescriptionLocalizations({ fr: m.c4_seasons_opt_saison({}, { locale: 'fr' }) }).setRequired(true)))
  .addSubcommand((sub) =>
    sub.setName('history')
      .setDescription(m.c4_seasons_history_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_seasons_history_desc({}, { locale: 'fr' }) })
      .addUserOption((opt) => opt.setName('membre').setDescription(m.c4_seasons_opt_membre({}, { locale: 'en' })).setDescriptionLocalizations({ fr: m.c4_seasons_opt_membre({}, { locale: 'fr' }) })));

export const seasonsCommand = { data } satisfies SlashCommandDefinition;
