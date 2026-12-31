/**
 * `/duty` (`/service`) : se déclarer en service ou hors service. Le rôle « En
 * service » (`Guild.onDutyRoleId`) signale aux membres et au staff qui est
 * disponible pour modérer. Aussi piloté par le panneau de service.
 */
import type { SlashCommandDefinition } from '../../commands.js';
import { PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'mt_duty')
  .setDefaultMemberPermissions(PermissionFlagsBits.ModerateMembers)
  .addSubcommand((sub) => localized(sub, 'mt_duty_start'))
  .addSubcommand((sub) => localized(sub, 'mt_duty_end'))
  .addSubcommand((sub) => localized(sub, 'mt_duty_list'))
  .addSubcommand((sub) =>
    localized(sub, 'mt_duty_role').addRoleOption((opt) => localized(opt, 'mt_duty_opt_role').setRequired(true)),
  );

export const dutyCommand = { data } satisfies SlashCommandDefinition;
