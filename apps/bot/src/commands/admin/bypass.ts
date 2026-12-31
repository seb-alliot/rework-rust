import { PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';

const data = new SlashCommandBuilder()
  .setName('bypass')
  .setDescription('One-time exemptions from the security filters')
  .setDescriptionLocalizations({ fr: 'Exemptions ponctuelles des protections' })
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageGuild)
  .addSubcommand((sub) =>
    sub
      .setName('bot')
      .setDescription('Let a bot join once within 10 minutes without being kicked (owner only)')
      .setDescriptionLocalizations({ fr: 'Laisse un bot rejoindre une fois dans les 10 minutes sans être expulsé (propriétaire)' })
      .addUserOption((opt) =>
        opt
          .setName('bot')
          .setDescription('Bot to allow (empty: list the bots currently allowed)')
          .setDescriptionLocalizations({ fr: 'Bot à autoriser (vide : liste des bots autorisés)' })));

export const bypassCommand: SlashCommandDefinition = { data, };
