import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c4_clan');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub
      .setName('list')
      .setDescription(m.c4_clan_list_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_list_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((sub) =>
    sub
      .setName('leaderboard')
      .setDescription(m.c4_clan_leaderboard_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_leaderboard_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((sub) =>
    sub
      .setName('info')
      .setDescription(m.c4_clan_info_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_info_desc({}, { locale: 'fr' }) })
      .addStringOption((opt) =>
        opt
          .setName('nom')
          .setDescription(m.c4_clan_opt_nom({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c4_clan_opt_nom({}, { locale: 'fr' }) })
          .setRequired(true)
          .setAutocomplete(true)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName('paris')
      .setDescription(m.c4_clan_paris_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_paris_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((sub) =>
    sub
      .setName('historique')
      .setDescription(m.c4_clan_historique_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_historique_desc({}, { locale: 'fr' }) })
      .addIntegerOption((opt) =>
        opt
          .setName('saison')
          .setDescription(m.c4_clan_opt_saison({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c4_clan_opt_saison({}, { locale: 'fr' }) })
          .setRequired(false)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName('distribute')
      .setDescription(m.c4_clan_distribute_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_distribute_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((sub) =>
    sub
      .setName('clear')
      .setDescription(m.c4_clan_clear_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_clear_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((sub) =>
    sub
      .setName('dedupe')
      .setDescription(m.c4_clan_dedupe_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c4_clan_dedupe_desc({}, { locale: 'fr' }) })
  );

export const clanCommand = { data } satisfies SlashCommandDefinition;
