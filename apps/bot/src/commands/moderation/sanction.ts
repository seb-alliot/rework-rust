import type { UserContextCommandDefinition, SlashCommandDefinition } from '../../commands.js';
import {
  PermissionFlagsBits,
  SlashCommandBuilder,
  ContextMenuCommandBuilder,
  ApplicationCommandType,
} from 'discord.js';
import { getCommandMetadata, localized, plainMessage, type PlainMessageKey } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const DURATION_HELP = {
  en: m.b1_sanction_opt_duree({}, { locale: 'en' }),
  fr: m.b1_sanction_opt_duree({}, { locale: 'fr' }),
};
const meta = getCommandMetadata('b1_sanction');
const warnMeta = getCommandMetadata('b1_sanction_warn');
const toMeta = getCommandMetadata('b1_sanction_to');
const kickMeta = getCommandMetadata('b1_sanction_kick');
const banMeta = getCommandMetadata('b1_sanction_ban');
const tempbanMeta = getCommandMetadata('b1_sanction_tempban');
const softbanMeta = getCommandMetadata('b1_sanction_softban');
const jailMeta = getCommandMetadata('b1_sanction_jail');
const unjailMeta = getCommandMetadata('b1_sanction_unjail');
const listMeta = getCommandMetadata('b1_sanction_list');
const tableauMeta = getCommandMetadata('b1_sanction_tableau');
const contextMeta = getCommandMetadata('b1_sanction_context');

/** Décrit une option en anglais avec sa localisation française. */
const describe = (key: PlainMessageKey) => ({
  en: plainMessage(key)({}, { locale: 'en' }),
  fr: plainMessage(key)({}, { locale: 'fr' }),
});

const graviteChoice = (level: 0 | 1 | 2 | 3) => ({
  name: m[`b1_sanction_gravite_${level}`]({}, { locale: 'en' }),
  name_localizations: { fr: m[`b1_sanction_gravite_${level}`]({}, { locale: 'fr' }) },
  value: level,
});

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addSubcommand((sub) =>
    sub
      .setName(warnMeta.name)
      .setNameLocalizations(warnMeta.nameLocalizations)
      .setDescription(warnMeta.description)
      .setDescriptionLocalizations(warnMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_warn_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_warn_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_warn_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_warn_opt_raison').fr }).setRequired(true))
      .addIntegerOption((option) =>
        option
          .setName('gravite')
          .setDescription(describe('b1_sanction_warn_opt_gravite').en)
          .setDescriptionLocalizations({ fr: describe('b1_sanction_warn_opt_gravite').fr })
          .setRequired(false)
          .addChoices(graviteChoice(0), graviteChoice(1), graviteChoice(2), graviteChoice(3)),
      ),
  )
  .addSubcommand((sub) =>
    sub
      .setName(toMeta.name)
      .setNameLocalizations(toMeta.nameLocalizations)
      .setDescription(toMeta.description)
      .setDescriptionLocalizations(toMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_to_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_to_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('duree').setDescription(DURATION_HELP.en).setDescriptionLocalizations({ fr: DURATION_HELP.fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_to_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_to_opt_raison').fr }).setRequired(true)),
  )
  .addSubcommand((sub) =>
    sub
      .setName(kickMeta.name)
      .setNameLocalizations(kickMeta.nameLocalizations)
      .setDescription(kickMeta.description)
      .setDescriptionLocalizations(kickMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_kick_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_kick_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_kick_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_kick_opt_raison').fr }).setRequired(true))
      .addBooleanOption((option) => localized(option, 'b1_opt_delete_invites')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(banMeta.name)
      .setNameLocalizations(banMeta.nameLocalizations)
      .setDescription(banMeta.description)
      .setDescriptionLocalizations(banMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_ban_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_ban_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_ban_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_ban_opt_raison').fr }).setRequired(true))
      .addBooleanOption((option) => localized(option, 'b1_opt_delete_invites')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(tempbanMeta.name)
      .setNameLocalizations(tempbanMeta.nameLocalizations)
      .setDescription(tempbanMeta.description)
      .setDescriptionLocalizations(tempbanMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_tempban_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_tempban_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('duree').setDescription(DURATION_HELP.en).setDescriptionLocalizations({ fr: DURATION_HELP.fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_tempban_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_tempban_opt_raison').fr }).setRequired(true))
      .addBooleanOption((option) => localized(option, 'b1_opt_delete_invites')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(softbanMeta.name)
      .setNameLocalizations(softbanMeta.nameLocalizations)
      .setDescription(softbanMeta.description)
      .setDescriptionLocalizations(softbanMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_softban_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_softban_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_softban_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_softban_opt_raison').fr }).setRequired(true))
      .addBooleanOption((option) => localized(option, 'b1_opt_delete_invites')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(jailMeta.name)
      .setNameLocalizations(jailMeta.nameLocalizations)
      .setDescription(jailMeta.description)
      .setDescriptionLocalizations(jailMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_jail_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_jail_opt_membre').fr }).setRequired(true))
      .addStringOption((option) => option.setName('raison').setDescription(describe('b1_sanction_jail_opt_raison').en).setDescriptionLocalizations({ fr: describe('b1_sanction_jail_opt_raison').fr }).setRequired(true))
      .addStringOption((option) => option.setName('duree').setDescription(describe('b1_sanction_jail_opt_duree').en).setDescriptionLocalizations({ fr: describe('b1_sanction_jail_opt_duree').fr }).setRequired(false))
      .addBooleanOption((option) => localized(option, 'b1_opt_delete_invites')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(unjailMeta.name)
      .setNameLocalizations(unjailMeta.nameLocalizations)
      .setDescription(unjailMeta.description)
      .setDescriptionLocalizations(unjailMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_unjail_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_unjail_opt_membre').fr }).setRequired(true)),
  )
  .addSubcommand((sub) =>
    sub
      .setName(listMeta.name)
      .setNameLocalizations(listMeta.nameLocalizations)
      .setDescription(listMeta.description)
      .setDescriptionLocalizations(listMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_list_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_list_opt_membre').fr }).setRequired(true))
      .addBooleanOption((option) => localized(option, 'b1_opt_public')),
  )
  .addSubcommand((sub) =>
    sub
      .setName(tableauMeta.name)
      .setNameLocalizations(tableauMeta.nameLocalizations)
      .setDescription(tableauMeta.description)
      .setDescriptionLocalizations(tableauMeta.descriptionLocalizations)
      .addUserOption((option) => option.setName('membre').setDescription(describe('b1_sanction_tableau_opt_membre').en).setDescriptionLocalizations({ fr: describe('b1_sanction_tableau_opt_membre').fr }).setRequired(true))
      .addStringOption((option) =>
        option
          .setName('nom')
          .setDescription(describe('b1_sanction_tableau_opt_nom').en)
          .setDescriptionLocalizations({ fr: describe('b1_sanction_tableau_opt_nom').fr })
          .setRequired(true)
          .setAutocomplete(true)
      )
      .addStringOption((option) =>
        option
          .setName('raison')
          .setDescription(describe('b1_sanction_tableau_opt_raison').en)
          .setDescriptionLocalizations({ fr: describe('b1_sanction_tableau_opt_raison').fr })
          .setRequired(false)
      )
      .addIntegerOption((option) =>
        option
          .setName('bypass')
          .setDescription(describe('b1_sanction_tableau_opt_bypass').en)
          .setDescriptionLocalizations({ fr: describe('b1_sanction_tableau_opt_bypass').fr })
          .setRequired(false)
          .setMinValue(1)
          .setAutocomplete(true)
      ),
  );

const contextData = new ContextMenuCommandBuilder()
  .setName(contextMeta.name)
  .setNameLocalizations(contextMeta.nameLocalizations)
  .setType(ApplicationCommandType.User)
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers);

export const sanctionCommand = { data, } satisfies SlashCommandDefinition;
export const sanctionContextCommand = { data: contextData, } satisfies UserContextCommandDefinition;
