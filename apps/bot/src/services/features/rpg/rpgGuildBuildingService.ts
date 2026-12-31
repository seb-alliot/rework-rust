/**
 * Construction et lecture du village d'une guilde.
 *
 * Le trésor est commun : bâtir le débite, et l'avantage obtenu profite à tous les membres.
 * Seul le chef de guilde peut bâtir — à plusieurs décideurs, le premier arrivé viderait le
 * trésor sans que personne n'ait son mot à dire.
 */

import prisma from '../../../utils/db.js';
import {
  NO_GUILD_PERKS,
  aggregateGuildPerks,
  guildPerkCapsOf,
  type GuildPerkCaps,
  type GuildPerks,
} from './rpgGuildBuildings.js';
import { getRpgRules } from '../economyService.js';

export type VillageSettings = { enabled: boolean; costPct: number; caps: GuildPerkCaps };

/** Village ouvert ou non sur le serveur, coût des paliers et plafonds des avantages. */
export async function getVillageSettings(guildId: string): Promise<VillageSettings> {
  const rules = await getRpgRules(guildId);
  return { enabled: rules.villageEnabled, costPct: rules.guildBuildingCostPct, caps: guildPerkCapsOf(rules) };
}

/** Avantages d'un village selon les réglages : fermé, il n'accorde plus rien. */
export function villagePerks(built: { buildingId: string; level: number }[], settings: VillageSettings): GuildPerks {
  return settings.enabled ? aggregateGuildPerks(built, settings.caps) : NO_GUILD_PERKS;
}

/** Avantages d'un village, par identifiant de guilde RPG. */
export async function loadGuildPerks(rpgGuildId: string): Promise<GuildPerks> {
  // Le serveur de la guilde vient avec ses bâtiments : ses réglages bornent le village.
  const rpgGuild = await prisma.rpgGuild.findUnique({
    where: { id: rpgGuildId },
    select: { guildId: true, buildings: { select: { buildingId: true, level: true } } },
  });
  if (!rpgGuild) return NO_GUILD_PERKS;

  return villagePerks(rpgGuild.buildings, await getVillageSettings(rpgGuild.guildId));
}
