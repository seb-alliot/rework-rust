import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('rpg_raid_cmd');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub.setName('top')
      .setDescription(m.rpg_raid_cmd_top_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.rpg_raid_cmd_top_desc({}, { locale: 'fr' }) }));

export const raidCommand = { data, } satisfies SlashCommandDefinition;
