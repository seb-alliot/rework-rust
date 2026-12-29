/**
 * Analyse des tags de serveur portes par les membres et fiche detaillee d'un serveur.
 */

import type { Client } from 'discord.js';
import prisma from '../../utils/db.js';
import { getDateKey } from './analyticsService.js';
import { ensureServerTagSchemaPatches } from '../../utils/schemaPatches.js';
import { type ServerProfile } from './serverProfileService.js';

export interface ServerTagServerSummary {
  guildId: string;
  name: string | null;
  iconUrl: string | null;
  tag: string | null;
  badgeUrl: string | null;
  count: number;
  share: number;
  isOwnGuild: boolean;
  botPresent: boolean;
}

export interface ServerTagMemberItem {
  userId: string;
  name: string;
  username: string | null;
  avatarUrl: string | null;
  tag: string;
  badgeUrl: string | null;
  serverId: string;
  serverName: string | null;
  isOwnGuild: boolean;
  updatedAt: string | null;
}

export interface ServerTagsAnalyticsResult {
  totalMembers: number;
  taggedMembers: number;
  ownGuildTagged: number;
  externalTagged: number;
  untaggedMembers: number;
  serverCount: number;
  ownGuild: {
    guildId: string;
    name: string;
    iconUrl: string | null;
    tag: string | null;
    badgeUrl: string | null;
    count: number;
  };
  servers: ServerTagServerSummary[];
  members: ServerTagMemberItem[];
}

export interface ServerDetailsAsset {
  id: string;
  kind: 'emoji' | 'sticker';
  name: string | null;
  animated: boolean;
  imageUrl: string;
  uses: number;
}

export interface ServerDetailsResult {
  server: {
    guildId: string;
    name: string | null;
    iconUrl: string | null;
    bannerUrl: string | null;
    description: string | null;
    memberCount: number | null;
    onlineCount: number | null;
    tag: string | null;
    badgeUrl: string | null;
    isOwnGuild: boolean;
    botPresent: boolean;
    source: string;
  };
  tagHolders: {
    count: number;
    members: Array<{
      userId: string;
      name: string;
      username: string | null;
      avatarUrl: string | null;
      tag: string;
      badgeUrl: string | null;
      updatedAt: string | null;
    }>;
  };
  assets: {
    emojis: ServerDetailsAsset[];
    stickers: ServerDetailsAsset[];
    totalUses: number;
    /** Utilisations par jour des emojis/stickers du serveur, 30 derniers jours (jours vides inclus). */
    usageByDay: Array<{ date: string; count: number }>;
  };
  /** Liens publics et caractéristiques Discord : invitation par défaut, découverte, tags. */
  profile: ServerProfile;
  /** Activité des porteurs du tag sur le serveur actif (profils en base). */
  activity: {
    messages: number;
    voiceHours: number;
    active7d: number;
    /** Part des membres du serveur actif qui portent le tag, en %. null si effectif inconnu. */
    shareOfGuild: number | null;
  };
}

/**
 * Releve du soir : combien de membres portent le tag de CE serveur. Sert a
 * rapprocher la courbe des porteurs des arrivees de source inconnue
 * (Discord ne dit pas qu'une arrivee vient d'un tag). Ignore les serveurs
 * sans aucun porteur : pas de tag, rien a mesurer.
 */
export async function snapshotTagHolders(client: Client): Promise<void> {
  await ensureServerTagSchemaPatches();
  const dateKey = getDateKey();
  for (const guildId of client.guilds.cache.keys()) {
    try {
      const tagHolders = await prisma.memberProfile.count({
        where: { guildId, primaryGuildId: guildId, guildLeftAt: null, isBot: false },
      });
      if (tagHolders === 0) continue;
      await prisma.guildDailyStat.upsert({
        where: { guildId_dateKey: { guildId, dateKey } },
        create: { guildId, dateKey, tagHolders },
        update: { tagHolders },
      });
    } catch {
      // Un serveur en echec ne bloque pas les suivants.
    }
  }
}
