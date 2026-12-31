import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_prestige');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub
      .setName('rank')
      .setDescription(m.b5_prestige_rank_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestige_rank_desc({}, { locale: 'fr' }) })
      .addUserOption((option) =>
        option
          .setName('membre')
          .setDescription(m.b5_prestige_opt_member({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestige_opt_member({}, { locale: 'fr' }) }),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName('top')
      .setDescription(m.b5_prestige_top_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestige_top_desc({}, { locale: 'fr' }) }),
  )
  .addSubcommand((sub) =>
    sub
      .setName('streaks')
      .setDescription(m.b5_prestige_streaks_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestige_streaks_desc({}, { locale: 'fr' }) }),
  )
  .addSubcommand((sub) =>
    sub
      .setName('global')
      .setDescription(m.b5_prestige_global_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestige_global_desc({}, { locale: 'fr' }) }),
  )
  .addSubcommand((sub) =>
    sub
      .setName('global-optout')
      .setDescription(m.b5_prestige_optout_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_prestige_optout_desc({}, { locale: 'fr' }) })
      .addBooleanOption((option) =>
        option
          .setName('visible')
          .setDescription(m.b5_prestige_opt_optout_state({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_prestige_opt_optout_state({}, { locale: 'fr' }) })
          .setRequired(true),
      ),
  );

export const prestigeCommand = { data } satisfies SlashCommandDefinition;
