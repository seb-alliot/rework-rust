import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_prestigeadmin');

const EVENT_CHOICES = [
  { name: 'Message Rush', value: 'MESSAGE_RUSH' },
  { name: 'Reaction Storm', value: 'REACTION_STORM' },
  { name: 'Vocal Time', value: 'VOCAL_TIME' },
  { name: 'Custom', value: 'CUSTOM' },
];

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageGuild)
  .addSubcommand((sub) =>
    sub
      .setName('setup')
      .setDescription(m.b5_prestigeadmin_setup_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_setup_desc({}, { locale: 'fr' }) })
      .addBooleanOption((opt) =>
        opt
          .setName('active')
          .setDescription(m.b5_prestigeadmin_opt_enabled({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_enabled({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addNumberOption((opt) =>
        opt
          .setName('rp_par_xp')
          .setDescription(m.b5_prestigeadmin_opt_rp_per_xp({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_rp_per_xp({}, { locale: 'fr' }) })
          .setMinValue(0)
          .setMaxValue(10),
      )
      .addIntegerOption((opt) =>
        opt
          .setName('plafond_journalier')
          .setDescription(m.b5_prestigeadmin_opt_daily_cap({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_daily_cap({}, { locale: 'fr' }) })
          .setMinValue(0),
      )
      .addChannelOption((opt) =>
        opt
          .setName('salon_annonces')
          .setDescription(m.b5_prestigeadmin_opt_announce_channel({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_announce_channel({}, { locale: 'fr' }) })
          .addChannelTypes(ChannelType.GuildText, ChannelType.GuildAnnouncement),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('decay')
      .setDescription(m.b5_prestigeadmin_decay_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_decay_desc({}, { locale: 'fr' }) })
      .addBooleanOption((opt) =>
        opt
          .setName('active')
          .setDescription(m.b5_prestigeadmin_opt_decay_enabled({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_decay_enabled({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addIntegerOption((opt) =>
        opt
          .setName('jours_tolerance')
          .setDescription(m.b5_prestigeadmin_opt_decay_grace({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_decay_grace({}, { locale: 'fr' }) })
          .setMinValue(0)
          .setMaxValue(60),
      )
      .addIntegerOption((opt) =>
        opt
          .setName('rp_par_jour')
          .setDescription(m.b5_prestigeadmin_opt_decay_rp({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_decay_rp({}, { locale: 'fr' }) })
          .setMinValue(0),
      )
      .addStringOption((opt) =>
        opt
          .setName('palier_plancher')
          .setDescription(m.b5_prestigeadmin_opt_decay_floor({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_decay_floor({}, { locale: 'fr' }) })
          .setAutocomplete(true),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('event')
      .setDescription(m.b5_prestigeadmin_event_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_event_desc({}, { locale: 'fr' }) })
      .addStringOption((opt) =>
        opt
          .setName('type')
          .setDescription(m.b5_prestigeadmin_opt_event_type({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_event_type({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(...EVENT_CHOICES),
      )
      .addIntegerOption((opt) =>
        opt
          .setName('duree_minutes')
          .setDescription(m.b5_prestigeadmin_opt_event_minutes({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_event_minutes({}, { locale: 'fr' }) })
          .setRequired(true)
          .setMinValue(5)
          .setMaxValue(1440),
      )
      .addNumberOption((opt) =>
        opt
          .setName('multiplicateur')
          .setDescription(m.b5_prestigeadmin_opt_event_multiplier({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_event_multiplier({}, { locale: 'fr' }) })
          .setMinValue(1)
          .setMaxValue(10),
      )
      .addStringOption((opt) =>
        opt
          .setName('nom')
          .setDescription(m.b5_prestigeadmin_opt_event_name({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_event_name({}, { locale: 'fr' }) }),
      )
      .addChannelOption((opt) =>
        opt
          .setName('salon')
          .setDescription(m.b5_prestigeadmin_opt_event_channel({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_event_channel({}, { locale: 'fr' }) })
          .addChannelTypes(ChannelType.GuildText, ChannelType.GuildAnnouncement),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('role')
      .setDescription(m.b5_prestigeadmin_role_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_role_desc({}, { locale: 'fr' }) })
      .addStringOption((opt) =>
        opt
          .setName('palier')
          .setDescription(m.b5_prestigeadmin_opt_tier({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_tier({}, { locale: 'fr' }) })
          .setRequired(true)
          .setAutocomplete(true),
      )
      .addRoleOption((opt) =>
        opt
          .setName('role')
          .setDescription(m.b5_prestigeadmin_opt_role({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_role({}, { locale: 'fr' }) }),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('adjust')
      .setDescription(m.b5_prestigeadmin_adjust_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_adjust_desc({}, { locale: 'fr' }) })
      .addUserOption((opt) =>
        opt
          .setName('membre')
          .setDescription(m.b5_prestigeadmin_opt_member({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_member({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addIntegerOption((opt) =>
        opt
          .setName('rp')
          .setDescription(m.b5_prestigeadmin_opt_amount({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_amount({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addStringOption((opt) =>
        opt
          .setName('motif')
          .setDescription(m.b5_prestigeadmin_opt_reason({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_opt_reason({}, { locale: 'fr' }) }),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('status')
      .setDescription(m.b5_prestigeadmin_status_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestigeadmin_status_desc({}, { locale: 'fr' }) }),
  );

export const prestigeAdminCommand = { data } satisfies SlashCommandDefinition;
