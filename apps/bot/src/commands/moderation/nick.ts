/** `/nick` : changer le pseudo d'un membre, ou le réinitialiser si `nickname` est absent. */
import type { SlashCommandDefinition } from '../../commands.js';
import { PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'mt_nick')
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageNicknames)
  .addUserOption((opt) => localized(opt, 'mt_nick_opt_member').setRequired(true))
  .addStringOption((opt) => localized(opt, 'mt_nick_opt_nickname').setMaxLength(32));

export const nickCommand = { data, } satisfies SlashCommandDefinition;
