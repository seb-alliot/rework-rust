/**
 * `/staff-panel` : panneaux à poster dans les salons du staff (Components V2).
 *  - `roles`    : boutons pour prendre ou retirer des rôles en libre-service ;
 *  - `duty`     : boutons En service / Hors service (voir `/duty`) ;
 *  - `commands` : rappel des commandes de modération utiles.
 */
import type { SlashCommandDefinition } from '../../commands.js';
import { ChannelType, PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'mt_panel')
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageGuild)
  .addSubcommand((sub) => {
    localized(sub, 'mt_panel_roles');
    sub.addRoleOption((opt) => localized(opt, 'mt_panel_opt_role1').setRequired(true));
    sub.addRoleOption((opt) => localized(opt, 'mt_panel_opt_role2'));
    sub.addRoleOption((opt) => localized(opt, 'mt_panel_opt_role3'));
    sub.addRoleOption((opt) => localized(opt, 'mt_panel_opt_role4'));
    sub.addRoleOption((opt) => localized(opt, 'mt_panel_opt_role5'));
    return sub.addChannelOption((opt) => localized(opt, 'mt_panel_opt_channel').addChannelTypes(ChannelType.GuildText));
  })
  .addSubcommand((sub) =>
    localized(sub, 'mt_panel_duty').addChannelOption((opt) => localized(opt, 'mt_panel_opt_channel').addChannelTypes(ChannelType.GuildText)),
  )
  .addSubcommand((sub) =>
    localized(sub, 'mt_panel_commands').addChannelOption((opt) => localized(opt, 'mt_panel_opt_channel').addChannelTypes(ChannelType.GuildText)),
  );

export const staffPanelCommand = { data } satisfies SlashCommandDefinition;
