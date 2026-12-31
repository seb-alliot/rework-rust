import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { localized } from '../../utils/i18n.js';

const data = localized(new SlashCommandBuilder(), 'mtr_cmd').setDMPermission(false);

export const modRecapCommand: SlashCommandDefinition = { data, };
