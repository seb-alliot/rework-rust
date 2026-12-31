import type { UserContextCommandDefinition, SlashCommandDefinition } from '../../commands.js';
import {
  ContextMenuCommandBuilder,
  PermissionFlagsBits,
  SlashCommandBuilder,
  ApplicationCommandType,
} from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b1_note');
const contextMeta = getCommandMetadata('b1_note_context');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addUserOption((option) =>
    option
      .setName('membre')
      .setDescription(m.b1_note_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b1_note_opt_membre({}, { locale: 'fr' }) })
      .setRequired(true),
  );

const contextData = new ContextMenuCommandBuilder()
  .setName(contextMeta.name)
  .setNameLocalizations(contextMeta.nameLocalizations)
  .setType(ApplicationCommandType.User)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers);

export const noteCommand = { data, } satisfies SlashCommandDefinition;
export const noteContextCommand = { data: contextData, } satisfies UserContextCommandDefinition;
