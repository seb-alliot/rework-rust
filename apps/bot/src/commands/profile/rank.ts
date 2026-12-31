import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_rank');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b5_rank_opt_member({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_rank_opt_member({}, { locale: 'fr' }) })
      .setRequired(false),
  );

export const rankCommand = { data, } satisfies SlashCommandDefinition;
