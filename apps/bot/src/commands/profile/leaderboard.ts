import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c5_leaderboard');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption((option) =>
    option
      .setName('type')
      .setDescription(m.c5_leaderboard_opt_type({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_leaderboard_opt_type({}, { locale: 'fr' }) })
      .setRequired(true)
      .addChoices(
        { name: m.c5_leaderboard_opt_type_choice_messages({}, { locale: 'en' }), value: 'messages' },
        { name: m.c5_leaderboard_opt_type_choice_voice({}, { locale: 'en' }), value: 'voice' },
        { name: m.c5_leaderboard_opt_type_choice_mixed({}, { locale: 'en' }), value: 'mixed' },
        { name: m.c5_leaderboard_opt_type_choice_xp({}, { locale: 'en' }), value: 'xp' },
      ),
  )
  .addStringOption((option) =>
    option
      .setName('style')
      .setDescription(m.c5_leaderboard_opt_style({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_leaderboard_opt_style({}, { locale: 'fr' }) })
      .setRequired(false)
      .addChoices(
        { name: m.c5_leaderboard_opt_style_choice_image({}, { locale: 'en' }), value: 'image' },
        { name: m.c5_leaderboard_opt_style_choice_embed({}, { locale: 'en' }), value: 'embed' },
      ),
  )
  .addIntegerOption((option) =>
    option
      .setName('periode')
      .setDescription(m.c5_leaderboard_opt_periode({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_leaderboard_opt_periode({}, { locale: 'fr' }) })
      .setRequired(false)
      .addChoices(
        { name: m.c5_leaderboard_opt_periode_choice_7({}, { locale: 'en' }), value: 7 },
        { name: m.c5_leaderboard_opt_periode_choice_30({}, { locale: 'en' }), value: 30 },
        { name: m.c5_leaderboard_opt_periode_choice_90({}, { locale: 'en' }), value: 90 },
      ),
  )
  .addBooleanOption((option) =>
    option
      .setName('auto_refresh')
      .setDescription(m.c5_leaderboard_opt_autorefresh({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c5_leaderboard_opt_autorefresh({}, { locale: 'fr' }) })
      .setRequired(false),
  );

export const leaderboardCommand = { data, } satisfies SlashCommandDefinition;
