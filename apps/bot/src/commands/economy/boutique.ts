import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { localized } from '../../utils/i18n.js';

/**
 * Boutique du serveur : rôles, objets, XP, abonnements et prestations, payés
 * en monnaie du bot. La même que sur le site communautaire (page Boutique).
 */
const data = localized(new SlashCommandBuilder(), 'shop_cmd');

export const boutiqueCommand = { data, } satisfies SlashCommandDefinition;
