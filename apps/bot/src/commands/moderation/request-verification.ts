import type { SlashCommandDefinition, UserContextCommandDefinition } from '../../commands.js';
import { PermissionFlagsBits, SlashCommandBuilder, ContextMenuCommandBuilder, ApplicationCommandType } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b1_reqverif');
const contextMeta = getCommandMetadata('b1_reqverif_context');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b1_reqverif_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b1_reqverif_opt_membre({}, { locale: 'fr' }) })
      .setRequired(true)
  )
  .addStringOption((option) =>
    option
      .setName('raison')
      .setDescription(m.b1_reqverif_opt_raison({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b1_reqverif_opt_raison({}, { locale: 'fr' }) })
      .setRequired(false)
  );

const contextData = new ContextMenuCommandBuilder()
  .setName(contextMeta.name)
  .setNameLocalizations(contextMeta.nameLocalizations)
  .setType(ApplicationCommandType.User)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers);

export const requestVerificationCommand = { data } satisfies SlashCommandDefinition;
export const requestVerificationContextCommand = { data: contextData } satisfies UserContextCommandDefinition;
