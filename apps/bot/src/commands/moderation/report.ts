import { SlashCommandBuilder, ContextMenuCommandBuilder, ApplicationCommandType } from 'discord.js';
import type { SlashCommandDefinition, MessageContextCommandDefinition, UserContextCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_report');
const contextMeta = getCommandMetadata('b2_report_context');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((opt) =>
    opt
      .setName('membre')
      .setDescription(m.b2_report_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_report_opt_membre({}, { locale: 'fr' }) })
      .setRequired(true))
  // Facultative : la raison se saisit dans la fenêtre d'envoi, pré-remplie avec celle-ci.
  .addStringOption((opt) =>
    opt
      .setName('raison')
      .setDescription(m.b2_report_opt_raison({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_report_opt_raison({}, { locale: 'fr' }) })
      .setRequired(false)
      .setMaxLength(1000));

const contextData = new ContextMenuCommandBuilder()
  .setName(contextMeta.name)
  .setNameLocalizations(contextMeta.nameLocalizations)
  .setType(ApplicationCommandType.Message);

const userContextData = new ContextMenuCommandBuilder()
  .setName(m.rpi_user_context_name({}, { locale: 'en' }))
  .setNameLocalizations({ fr: m.rpi_user_context_name({}, { locale: 'fr' }) })
  .setType(ApplicationCommandType.User);

export const reportCommand: SlashCommandDefinition = { data, };
export const reportUserContextCommand: UserContextCommandDefinition = { data: userContextData, };
export const reportMessageContextCommand: MessageContextCommandDefinition = {
  data: contextData,
};
