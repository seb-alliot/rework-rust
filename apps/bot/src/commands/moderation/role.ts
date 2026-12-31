import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata, localized } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_role');
const addMeta = getCommandMetadata('b2_role_add');
const removeMeta = getCommandMetadata('b2_role_remove');

const membresOption = <T extends { setName(n: string): T; setDescription(d: string): T; setDescriptionLocalizations(l: Record<string, string>): T; setRequired(r: boolean): T }>(option: T) =>
  option
    .setName('membres')
    .setDescription(m.b2_role_opt_membres({}, { locale: 'en' }))
    .setDescriptionLocalizations({ fr: m.b2_role_opt_membres({}, { locale: 'fr' }) })
    .setRequired(true);

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageRoles)
  .addSubcommand((sub) =>
    sub
      .setName(addMeta.name)
      .setNameLocalizations(addMeta.nameLocalizations)
      .setDescription(addMeta.description)
      .setDescriptionLocalizations(addMeta.descriptionLocalizations)
      .addRoleOption((option) =>
        option
          .setName('role')
          .setDescription(m.b2_role_add_opt_role({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b2_role_add_opt_role({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addStringOption(membresOption),
  )
  .addSubcommand((sub) =>
    sub
      .setName(removeMeta.name)
      .setNameLocalizations(removeMeta.nameLocalizations)
      .setDescription(removeMeta.description)
      .setDescriptionLocalizations(removeMeta.descriptionLocalizations)
      .addRoleOption((option) =>
        option
          .setName('role')
          .setDescription(m.b2_role_remove_opt_role({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b2_role_remove_opt_role({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addStringOption(membresOption),
  )
  .addSubcommand((sub) =>
    localized(sub, 'fi_role_info')
      .addRoleOption((option) => localized(option, 'fi_role_info_opt').setRequired(true)),
  );

export const roleCommand = { data } satisfies SlashCommandDefinition;
