import { ContextMenuCommandBuilder, ApplicationCommandType } from 'discord.js';
import type { MessageContextCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';

const fromMeta = getCommandMetadata('b2_msgtranscript_from_context');
const contextMeta = getCommandMetadata('b2_msgtranscript_context');

const fromData = new ContextMenuCommandBuilder()
  .setName(fromMeta.name)
  .setNameLocalizations(fromMeta.nameLocalizations)
  .setType(ApplicationCommandType.Message);

const contextData = new ContextMenuCommandBuilder()
  .setName(contextMeta.name)
  .setNameLocalizations(contextMeta.nameLocalizations)
  .setType(ApplicationCommandType.Message);

export const messageTranscriptFromContextCommand = { data: fromData, } satisfies MessageContextCommandDefinition;
export const messageTranscriptContextCommand = { data: contextData, } satisfies MessageContextCommandDefinition;
