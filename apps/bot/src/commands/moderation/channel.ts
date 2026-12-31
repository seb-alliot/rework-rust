import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata, localized } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b4_channel');
const clearMeta = getCommandMetadata('b4_channel_clear');
const duplicateMeta = getCommandMetadata('b4_channel_duplicate');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageChannels)
  .addSubcommand((sub) =>
    sub
      .setName(clearMeta.name)
      .setNameLocalizations(clearMeta.nameLocalizations)
      .setDescription(clearMeta.description)
      .setDescriptionLocalizations(clearMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(duplicateMeta.name)
      .setNameLocalizations(duplicateMeta.nameLocalizations)
      .setDescription(duplicateMeta.description)
      .setDescriptionLocalizations(duplicateMeta.descriptionLocalizations)
      .addChannelOption((option) =>
        option
          .setName('salon')
          .setDescription(m.b4_channel_duplicate_opt_salon({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_channel_duplicate_opt_salon({}, { locale: 'fr' }) })
          .setRequired(false),
      )
      .addStringOption((option) =>
        option
          .setName('nom')
          .setDescription(m.b4_channel_duplicate_opt_nom({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_channel_duplicate_opt_nom({}, { locale: 'fr' }) })
          .setRequired(false),
      ),
  )
  .addSubcommand((sub) =>
    localized(sub, 'fi_channel_info')
      .addChannelOption((option) => localized(option, 'fi_channel_info_opt').setRequired(false)),
  );

export const channelCommand = { data } satisfies SlashCommandDefinition;
