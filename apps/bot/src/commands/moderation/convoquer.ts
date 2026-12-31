import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata, plainMessage, type PlainMessageKey } from '../../utils/i18n.js';
import { EXPIRY_ACTIONS, type ExpiryAction } from '../../services/moderation/convocationRules.js';

const meta = getCommandMetadata('b1_convoc');

const localized = (key: PlainMessageKey) => ({
  en: plainMessage(key)({}, { locale: 'en' }),
  fr: plainMessage(key)({}, { locale: 'fr' }),
});

const expiryChoice = (action: ExpiryAction) => {
  const label = localized(`b1_convoc_expiry_${action.toLowerCase() as Lowercase<typeof action>}`);
  return { name: label.en, name_localizations: { fr: label.fr }, value: action };
};

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addUserOption((o) => o.setName('membre').setDescription(localized('b1_convoc_opt_membre').en)
    .setDescriptionLocalizations({ fr: localized('b1_convoc_opt_membre').fr }).setRequired(true))
  .addStringOption((o) => o.setName('raison').setDescription(localized('b1_convoc_opt_raison').en)
    .setDescriptionLocalizations({ fr: localized('b1_convoc_opt_raison').fr }).setRequired(true).setMaxLength(1000))
  .addIntegerOption((o) => o.setName('delai').setDescription(localized('b1_convoc_opt_delai').en)
    .setDescriptionLocalizations({ fr: localized('b1_convoc_opt_delai').fr }).setMinValue(1).setMaxValue(336))
  .addStringOption((o) => o.setName('expiration').setDescription(localized('b1_convoc_opt_expiration').en)
    .setDescriptionLocalizations({ fr: localized('b1_convoc_opt_expiration').fr })
    .addChoices(...EXPIRY_ACTIONS.map(expiryChoice)))
  .addChannelOption((o) => o.setName('salon_attente').setDescription(localized('b1_convoc_opt_salon_attente').en)
    .setDescriptionLocalizations({ fr: localized('b1_convoc_opt_salon_attente').fr })
    .addChannelTypes(ChannelType.GuildVoice, ChannelType.GuildStageVoice));

export const convoquerCommand = { data, } satisfies SlashCommandDefinition;
