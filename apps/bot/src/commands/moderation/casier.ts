import type { UserContextCommandDefinition, SlashCommandDefinition } from '../../commands.js';
import {
  PermissionFlagsBits,
  SlashCommandBuilder,
  ContextMenuCommandBuilder,
  ApplicationCommandType,
} from 'discord.js';
import { getCommandMetadata, localized } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_casier');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addSubcommand((sub) =>
    sub
      .setName('voir')
      .setDescription(m.b5_casier_voir_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_casier_voir_desc({}, { locale: 'fr' }) })
      .addUserOption((option) => option.setName('membre').setDescription(m.b5_casier_opt_member({}, { locale: 'en' })).setDescriptionLocalizations({ fr: m.b5_casier_opt_member({}, { locale: 'fr' }) }).setRequired(false))
      .addStringOption((option) => option.setName('id').setDescription(m.b5_casier_opt_id({}, { locale: 'en' })).setDescriptionLocalizations({ fr: m.b5_casier_opt_id({}, { locale: 'fr' }) }).setRequired(false))
      .addBooleanOption((option) => localized(option, 'b1_opt_public')),
  )
  .addSubcommand((sub) =>
    localized(sub, 'b5_casier_clear').addUserOption((option) => localized(option, 'b5_casier_clear_opt_member').setRequired(false)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'mt_sheet')
      .addUserOption((option) => localized(option, 'mt_sheet_opt_member').setRequired(true))
      .addBooleanOption((option) => localized(option, 'mt_sheet_opt_public')),
  );

const contextData = new ContextMenuCommandBuilder()
  .setName(m.b5_casier_context_name({}, { locale: 'en' }))
  .setNameLocalizations({ fr: m.b5_casier_context_name({}, { locale: 'fr' }) })
  .setType(ApplicationCommandType.User)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers);

export const casierCommand = { data, } satisfies SlashCommandDefinition;
export const casierContextCommand = { data: contextData, } satisfies UserContextCommandDefinition;
