import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { MAX_XP } from '@kotbo/shared';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c2_leveling');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .addSubcommandGroup(group =>
    group
      .setName('xp')
      .setDescription(m.c2_leveling_group_xp_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_leveling_group_xp_desc({}, { locale: 'fr' }) })
      .addSubcommand(sub =>
        sub
          .setName('add')
          .setDescription(m.c2_leveling_xp_add_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_xp_add_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('montant')
            .setDescription(m.c2_leveling_xp_add_amount_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_xp_add_amount_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(1).setMaxValue(MAX_XP))
      )
      .addSubcommand(sub =>
        sub
          .setName('remove')
          .setDescription(m.c2_leveling_xp_remove_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_xp_remove_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('montant')
            .setDescription(m.c2_leveling_xp_remove_amount_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_xp_remove_amount_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(1).setMaxValue(MAX_XP))
      )
      .addSubcommand(sub =>
        sub
          .setName('set')
          .setDescription(m.c2_leveling_xp_set_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_xp_set_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('montant')
            .setDescription(m.c2_leveling_xp_set_amount_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_xp_set_amount_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(0).setMaxValue(MAX_XP))
      )
      .addSubcommand(sub =>
        sub
          .setName('voir')
          .setDescription(m.c2_leveling_voir_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_voir_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
      )
      .addSubcommand(sub =>
        sub
          .setName('reset')
          .setDescription(m.c2_leveling_reset_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_reset_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
      )
  )
  .addSubcommandGroup(group =>
    group
      .setName('level')
      .setDescription(m.c2_leveling_group_level_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_leveling_group_level_desc({}, { locale: 'fr' }) })
      .addSubcommand(sub =>
        sub
          .setName('add')
          .setDescription(m.c2_leveling_level_add_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_level_add_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('montant')
            .setDescription(m.c2_leveling_level_add_amount_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_level_add_amount_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(1))
      )
      .addSubcommand(sub =>
        sub
          .setName('remove')
          .setDescription(m.c2_leveling_level_remove_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_level_remove_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('montant')
            .setDescription(m.c2_leveling_level_remove_amount_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_level_remove_amount_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(1))
      )
      .addSubcommand(sub =>
        sub
          .setName('set')
          .setDescription(m.c2_leveling_level_set_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_level_set_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
          .addIntegerOption(option => option.setName('niveau')
            .setDescription(m.c2_leveling_level_set_niveau_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_level_set_niveau_desc({}, { locale: 'fr' }) })
            .setRequired(true).setMinValue(0))
      )
      .addSubcommand(sub =>
        sub
          .setName('voir')
          .setDescription(m.c2_leveling_voir_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_voir_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
      )
      .addSubcommand(sub =>
        sub
          .setName('reset')
          .setDescription(m.c2_leveling_reset_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c2_leveling_reset_desc({}, { locale: 'fr' }) })
          .addUserOption(option => option.setName('membre')
            .setDescription(m.c2_leveling_opt_membre_desc({}, { locale: 'en' }))
            .setDescriptionLocalizations({ fr: m.c2_leveling_opt_membre_desc({}, { locale: 'fr' }) })
            .setRequired(true))
      )
  );

export const levelingCommand = { data, } satisfies SlashCommandDefinition;
