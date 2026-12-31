import { PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'rv_cmd')
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addUserOption((opt) => localized(opt, 'rv_opt_member').setRequired(true));

export const reverifyCommand: SlashCommandDefinition = { data, };
