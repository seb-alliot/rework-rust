/**
 * Annuaire des membres dans Redis, pour le dashboard.
 *
 * Le pseudo, l'avatar, les rôles et le statut en ligne d'un membre ne vivent
 * que dans le cache de discord.js : toute page qui les affiche devait
 * interroger ce process, et attendre Discord pour ceux qu'il ne connaît pas.
 * On les recopie donc dans Redis au fil des événements ; le dashboard les lit
 * en un appel groupé, après sa requête en base.
 *
 * Cinq clés par serveur, rangées hors du préfixe `guild:<id>:` pour que
 * `cache.invalidateGuild` ne les vide pas à chaque écriture :
 *  - `discord-members:<serveur>` : identifiant → fiche JSON (`DirectoryMember`).
 *    Un membre parti y reste, marqué `onServer: false`, pour pouvoir encore
 *    être nommé.
 *  - `discord-presences:<serveur>` : identifiant → `online`, `idle` ou `dnd`.
 *    Un membre absent de la table est hors ligne ou inconnu.
 *  - `discord-voice:<serveur>` : identifiant → salon vocal occupé.
 *  - `discord-bots:<serveur>` : ensemble des bots connus, pour que les
 *    compteurs « en ligne » et « en vocal » ne comptent que des humains.
 *  - `discord-directory:<serveur>` : `complete` (`1` ou `0`) dit si l'annuaire
 *    tient tous les membres du serveur, `memberCount` leur nombre selon Discord.
 *    Un lecteur qui doit compter sur tous les membres (porteurs du tag…) ne se
 *    fie à l'annuaire que s'il est complet.
 *
 * Les quatre dernières sont l'image du cache à un instant : elles sont
 * réécrites en entier à chaque passe et expirent si le bot s'arrête. Une clé
 * absente veut dire « on ne sait pas », pas « personne ».
 *
 * Le refus individuel du suivi de présence n'est pas appliqué ici : il peut
 * changer à tout moment, c'est au lecteur de le vérifier, comme le font déjà
 * les routes du dashboard.
 */
import {
  Events,
  type Client,
  type Guild,
  type GuildMember,
  type PartialGuildMember,
  type Presence,
  type VoiceState,
} from 'discord.js';
import { getRedis } from '../infra/redis.js';
import { logger } from '../utils/logger.js';
import { extractPrimaryGuildTag } from '../services/core/serverTagService.js';
import { resolveMemberAvatarUrl } from '../services/moderation/memberIdentityService.js';

export type DirectoryMember = {
  username: string;
  globalName: string | null;
  displayName: string;
  /** `null` quand le membre n'a aucune photo : le dashboard rend une initiale. */
  avatarUrl: string | null;
  isBot: boolean;
  serverTag: { guildId: string; tag: string; badgeUrl: string | null } | null;
  /** Début du boost en cours (ISO). */
  boostingSince: string | null;
  joinedAt: string | null;
  /** Rôles portés, sans `@everyone`. */
  roles: string[];
  /** Rôles portés au départ, que le bot Rust garde pour les rendre au retour. */
  rolesBefore?: string[];
  onServer: boolean;
};

export const membersKey = (guildId: string) => `discord-members:${guildId}`;
export const presencesKey = (guildId: string) => `discord-presences:${guildId}`;
export const voiceKey = (guildId: string) => `discord-voice:${guildId}`;
export const botsKey = (guildId: string) => `discord-bots:${guildId}`;
export const directoryKey = (guildId: string) => `discord-directory:${guildId}`;

/** Un annuaire que plus aucun bot n'entretient finit par disparaître. */
const MEMBERS_KEPT_SECONDS = 30 * 24 * 3600;
/**
 * Présences, vocal et bots sont réécrits en entier à chaque passe : si le bot
 * s'arrête, ces clés expirent au lieu de laisser des membres « en ligne » pour
 * toujours.
 */
const LIVE_REWRITE_MS = 5 * 60 * 1000;
const LIVE_KEPT_SECONDS = 10 * 60;
const FIELDS_PER_WRITE = 500;

const SHOWN_STATUSES = new Set(['online', 'idle', 'dnd']);

/** Une coupure de Redis ne doit pas remplir le journal à chaque événement. */
let nextWarningAt = 0;
function warnOnce(action: string, error: unknown): void {
  if (Date.now() < nextWarningAt) return;
  nextWarningAt = Date.now() + 60_000;
  logger.warn('MemberDirectory', `${action} impossible :`, error);
}

export function directoryEntry(member: GuildMember): DirectoryMember {
  const tag = extractPrimaryGuildTag(member.user);
  return {
    username: member.user.username,
    globalName: member.user.globalName ?? null,
    displayName: member.displayName ?? member.user.globalName ?? member.user.username,
    avatarUrl: resolveMemberAvatarUrl(member, 256),
    isBot: member.user.bot,
    serverTag: tag ? { guildId: tag.guildId, tag: tag.tag, badgeUrl: tag.badgeUrl } : null,
    boostingSince: member.premiumSince?.toISOString() ?? null,
    joinedAt: member.joinedAt?.toISOString() ?? null,
    roles: [...member.roles.cache.keys()].filter((roleId) => roleId !== member.guild.id),
    onServer: true,
  };
}

async function publishMembers(guildId: string, members: Iterable<GuildMember>): Promise<void> {
  const redis = getRedis();
  if (!redis) return;

  let fields: string[] = [];
  let bots: string[] = [];
  const flush = async () => {
    if (fields.length === 0) return;
    const batch = fields;
    const botBatch = bots;
    fields = [];
    bots = [];
    await redis.hset(membersKey(guildId), ...batch);
    if (botBatch.length > 0) await redis.sadd(botsKey(guildId), ...botBatch);
  };

  try {
    for (const member of members) {
      if (member.partial) continue;
      fields.push(member.id, JSON.stringify(directoryEntry(member)));
      if (member.user.bot) bots.push(member.id);
      if (fields.length >= FIELDS_PER_WRITE * 2) await flush();
    }
    await flush();
  } catch (error) {
    warnOnce(`Écriture des membres de ${guildId}`, error);
  }
}

/**
 * Garde la fiche d'un membre parti, ses rôles mis de côté. Le membre reçu est souvent
 * partiel : on repart de ce qui est déjà dans Redis.
 */
async function markDeparted(guildId: string, userId: string): Promise<void> {
  const redis = getRedis();
  if (!redis) return;
  try {
    await redis.hdel(presencesKey(guildId), userId);
    await redis.hdel(voiceKey(guildId), userId);
    await redis.srem(botsKey(guildId), userId);
    const stored = await redis.hget(membersKey(guildId), userId);
    if (!stored) return;
    const entry = JSON.parse(stored) as DirectoryMember;
    if (!entry.onServer) return;
    const departed: DirectoryMember = { ...entry, roles: [], rolesBefore: entry.roles, boostingSince: null, onServer: false };
    await redis.hset(membersKey(guildId), userId, JSON.stringify(departed));
  } catch (error) {
    warnOnce(`Départ de ${userId} sur ${guildId}`, error);
  }
}

async function publishPresence(presence: Presence): Promise<void> {
  const redis = getRedis();
  const guildId = presence.guild?.id;
  if (!redis || !guildId) return;
  try {
    if (SHOWN_STATUSES.has(presence.status)) {
      await redis.hset(presencesKey(guildId), presence.userId, presence.status);
    } else {
      await redis.hdel(presencesKey(guildId), presence.userId);
    }
  } catch (error) {
    warnOnce(`Écriture de la présence de ${presence.userId} sur ${guildId}`, error);
  }
}

async function publishVoice(old: VoiceState, state: VoiceState): Promise<void> {
  const redis = getRedis();
  if (!redis || old.channelId === state.channelId) return;
  try {
    if (state.channelId) await redis.hset(voiceKey(state.guild.id), state.id, state.channelId);
    else await redis.hdel(voiceKey(state.guild.id), state.id);
  } catch (error) {
    warnOnce(`Écriture du salon vocal de ${state.id} sur ${state.guild.id}`, error);
  }
}

/** Remplace d'un bloc présences, vocal et bots d'un serveur par ceux du cache. */
async function rewriteLive(guild: Guild): Promise<void> {
  const redis = getRedis();
  if (!redis) return;

  const presences: string[] = [];
  for (const presence of guild.presences.cache.values()) {
    if (SHOWN_STATUSES.has(presence.status)) presences.push(presence.userId, presence.status);
  }
  const voice: string[] = [];
  for (const state of guild.voiceStates.cache.values()) {
    if (state.channelId) voice.push(state.id, state.channelId);
  }
  const bots: string[] = [];
  for (const member of guild.members.cache.values()) {
    if (member.user.bot) bots.push(member.id);
  }

  try {
    // Une seule clé par transaction : valable aussi sur un cluster. Une clé
    // vide n'existe pas dans Redis : le repère `-` la fait exister, pour qu'un
    // serveur sans personne en ligne ne passe pas pour un serveur inconnu.
    const presencesWrite = redis.multi().del(presencesKey(guild.id)).hset(presencesKey(guild.id), '-', '-');
    for (let start = 0; start < presences.length; start += FIELDS_PER_WRITE * 2) {
      presencesWrite.hset(presencesKey(guild.id), ...presences.slice(start, start + FIELDS_PER_WRITE * 2));
    }
    await presencesWrite.expire(presencesKey(guild.id), LIVE_KEPT_SECONDS).exec();

    const voiceWrite = redis.multi().del(voiceKey(guild.id)).hset(voiceKey(guild.id), '-', '-');
    for (let start = 0; start < voice.length; start += FIELDS_PER_WRITE * 2) {
      voiceWrite.hset(voiceKey(guild.id), ...voice.slice(start, start + FIELDS_PER_WRITE * 2));
    }
    await voiceWrite.expire(voiceKey(guild.id), LIVE_KEPT_SECONDS).exec();

    const botsWrite = redis.multi().del(botsKey(guild.id)).sadd(botsKey(guild.id), '-');
    for (let start = 0; start < bots.length; start += FIELDS_PER_WRITE) {
      botsWrite.sadd(botsKey(guild.id), ...bots.slice(start, start + FIELDS_PER_WRITE));
    }
    await botsWrite.expire(botsKey(guild.id), LIVE_KEPT_SECONDS).exec();

    // discord.js ne garde que les membres déjà rencontrés : l'annuaire n'est
    // complet que si le cache l'est.
    const complete = guild.members.cache.size >= guild.memberCount;
    await redis
      .multi()
      .hset(directoryKey(guild.id), 'complete', complete ? '1' : '0', 'memberCount', String(guild.memberCount))
      .expire(directoryKey(guild.id), LIVE_KEPT_SECONDS)
      .exec();

    await redis.expire(membersKey(guild.id), MEMBERS_KEPT_SECONDS);
  } catch (error) {
    warnOnce(`Réécriture de l'état en direct de ${guild.id}`, error);
  }
}

/**
 * Marque partis les membres que l'annuaire croit présents et que le serveur
 * n'a plus : un départ pendant un arrêt du bot n'a émis aucun événement.
 *
 * Un départ ne se déduit que d'une liste complète : un membre absent d'un
 * cache partiel n'est pas pour autant parti.
 */
async function markMissedDepartures(guild: Guild): Promise<void> {
  const redis = getRedis();
  if (!redis || guild.members.cache.size < guild.memberCount) return;
  try {
    const stored = await redis.hgetall(membersKey(guild.id));
    for (const [userId, json] of Object.entries(stored)) {
      if (guild.members.cache.has(userId)) continue;
      const entry = JSON.parse(json) as DirectoryMember;
      if (entry.onServer) await markDeparted(guild.id, userId);
    }
  } catch (error) {
    warnOnce(`Rattrapage des départs de ${guild.id}`, error);
  }
}

async function publishGuild(guild: Guild): Promise<void> {
  await publishMembers(guild.id, guild.members.cache.values());
  await markMissedDepartures(guild);
  await rewriteLive(guild);
}

async function publishAllGuilds(client: Client): Promise<void> {
  for (const guild of [...client.guilds.cache.values()]) {
    await publishGuild(guild);
  }
}

async function rewriteAllLive(client: Client): Promise<void> {
  for (const guild of [...client.guilds.cache.values()]) {
    await rewriteLive(guild);
  }
}

/** À appeler une fois le client prêt : le cache des serveurs est alors rempli. */
export function registerMemberDirectory(client: Client): void {
  const publish = (member: GuildMember | PartialGuildMember) => {
    if (member.partial) return;
    void publishMembers(member.guild.id, [member]);
  };

  client.on(Events.GuildMemberAdd, publish);
  client.on(Events.GuildMemberUpdate, (_old, member) => publish(member));
  // Membre absent du cache : discord.js émet cet événement à la place de GuildMemberUpdate.
  client.on(Events.GuildMemberAvailable, publish);
  client.on(Events.GuildMemberRemove, (member) => void markDeparted(member.guild.id, member.id));

  // Chaque recherche de membres auprès de Discord nourrit l'annuaire au passage.
  client.on(Events.GuildMembersChunk, (members, guild) => void publishMembers(guild.id, members.values()));

  // Pseudo, avatar et tag de serveur changent sur le compte, pas sur le membre.
  client.on(Events.UserUpdate, (_old, user) => {
    for (const guild of client.guilds.cache.values()) {
      const member = guild.members.cache.get(user.id);
      if (member) publish(member);
    }
  });

  client.on(Events.PresenceUpdate, (old, presence) => {
    // L'événement part aussi à chaque changement d'activité : seul le statut compte ici.
    if (old?.status === presence.status) return;
    void publishPresence(presence);
  });

  client.on(Events.VoiceStateUpdate, (old, state) => void publishVoice(old, state));

  client.on(Events.GuildCreate, (guild) => void publishGuild(guild));
  client.on(Events.GuildDelete, (guild) => {
    for (const key of [presencesKey(guild.id), voiceKey(guild.id), botsKey(guild.id), directoryKey(guild.id)]) {
      void getRedis()?.del(key).catch((error: unknown) => {
        warnOnce(`Retrait de l'état en direct de ${guild.id}`, error);
      });
    }
  });

  void publishAllGuilds(client);
  setInterval(() => void rewriteAllLive(client), LIVE_REWRITE_MS).unref();
}
