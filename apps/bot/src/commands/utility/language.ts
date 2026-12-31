import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('languages');
const langMeta = getCommandMetadata('languages_lang');
const autoMeta = getCommandMetadata('languages_auto');
const currentMeta = getCommandMetadata('languages_current');
const rerenderMeta = getCommandMetadata('languages_rerender');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageGuild)
  .addSubcommand((sub) =>
    sub
      .setName(langMeta.name)
      .setNameLocalizations(langMeta.nameLocalizations)
      .setDescription(langMeta.description)
      .setDescriptionLocalizations(langMeta.descriptionLocalizations)
      .addStringOption((opt) =>
        opt
          .setName('langue')
          .setDescription(m.languages_lang_opt_langue({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.languages_lang_opt_langue({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(
            {
              name: m.language_choice_fr({}, { locale: 'en' }),
              name_localizations: { fr: m.language_choice_fr({}, { locale: 'fr' }) },
              value: 'fr',
            },
            {
              name: m.language_choice_en({}, { locale: 'en' }),
              name_localizations: { fr: m.language_choice_en({}, { locale: 'fr' }) },
              value: 'en',
            },
          ),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName(autoMeta.name)
      .setNameLocalizations(autoMeta.nameLocalizations)
      .setDescription(autoMeta.description)
      .setDescriptionLocalizations(autoMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(currentMeta.name)
      .setNameLocalizations(currentMeta.nameLocalizations)
      .setDescription(currentMeta.description)
      .setDescriptionLocalizations(currentMeta.descriptionLocalizations),
  )
  .addSubcommand((sub) =>
    sub
      .setName(rerenderMeta.name)
      .setNameLocalizations(rerenderMeta.nameLocalizations)
      .setDescription(rerenderMeta.description)
      .setDescriptionLocalizations(rerenderMeta.descriptionLocalizations),
  );

export const languageCommand = { data } satisfies SlashCommandDefinition;
