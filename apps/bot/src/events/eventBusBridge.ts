/**
 * Discord → KotboEventBus Bridge
 *
 * Listens to raw Discord.js client events and publishes normalized,
 * Discord-agnostic payloads onto the Kotbo Event Bus.
 *
 * Each module then subscribes to bus events instead of `client.on(...)` directly.
 * This is the single point where Discord coupling lives - modules behind the bus
 * only see plain typed objects, making them portable to a multi-process setup.
 */

import { Events, MessageFlags, type Client, type Message, type GuildMember } from 'discord.js';
import { kotboEventBus } from '@kotbo/core';
import { logger } from '../utils/logger.js';
import { admitJoiningMember, wasRefusedOnArrival } from '../services/moderation/joinAdmissionService.js';

/**
 * Bannissements récents, par `serveur:membre`. Un softban (bannir pour effacer
 * les messages, puis débannir aussitôt) passe par un vrai débannissement que
 * Discord ne distingue pas : sans cette mémoire, « sanction levée » partirait
 * pour une sanction qui vient au contraire d'être appliquée.
 */
const recentBans = new Map<string, number>();
const SOFTBAN_WINDOW_MS = 60_000;

function pruneRecentBans(now: number): void {
  for (const [key, bannedAt] of recentBans) {
    if (now - bannedAt > SOFTBAN_WINDOW_MS) recentBans.delete(key);
  }
}

export function registerEventBusBridge(client: Client): void {
  // ── MessageCreate ─────────────────────────────────────────────
  client.on(Events.MessageCreate, (message: Message) => {
    if (!message.inGuild()) return;

    kotboEventBus.publish('message:new', {
      guildId: message.guildId,
      channelId: message.channelId,
      authorId: message.author.id,
      authorTag: message.author.tag,
      content: message.content,
      isBot: message.author.bot,
      isCommand: message.content.startsWith('/'),
      hasReference: !!message.reference,
      messageId: message.id,
      attachmentCount: message.attachments.size,
      isInteraction: !!message.interaction || !!message.interactionMetadata || message.flags.has(MessageFlags.Ephemeral),
      timestamp: message.createdTimestamp,
    });
  });

  // ── GuildMemberAdd ────────────────────────────────────────────
  // Publiée seulement une fois l'arrivée admise : un compte refoulé (trop récent, raid,
  // verrouillage) ne doit recevoir ni rôle automatique, ni bienvenue, ni workflow.
  client.on(Events.GuildMemberAdd, async (member: GuildMember) => {
    if (!(await admitJoiningMember(member))) return;
    kotboEventBus.publish('member:join', {
      guildId: member.guild.id,
      userId: member.id,
      userTag: member.user.tag,
      isBot: member.user.bot,
      timestamp: Date.now(),
    });
  });

  // ── GuildMemberRemove ─────────────────────────────────────────
  // Le départ d'un compte refoulé à l'arrivée n'est pas publié, comme son arrivée : sans ça,
  // l'expulsion d'un compte trop récent déclenchait un message d'au revoir.
  client.on(Events.GuildMemberRemove, async (member) => {
    if (await wasRefusedOnArrival(member.guild.id, member.id)) return;
    kotboEventBus.publish('member:leave', {
      guildId: member.guild.id,
      userId: member.id,
      userTag: member.user?.tag ?? 'Unknown',
      isBot: member.user?.bot ?? false,
      timestamp: Date.now(),
    });
  });

  // ── GuildMemberUpdate ─────────────────────────────────────────
  client.on(Events.GuildMemberUpdate, (oldMember, newMember) => {
    if (oldMember.partial || newMember.partial) return;

    // Exclusion temporaire retirée avant son terme. Son expiration naturelle ne
    // produit aucun événement Discord : elle n'est donc pas signalée.
    const timeoutWasActive = (oldMember.communicationDisabledUntilTimestamp ?? 0) > Date.now();
    if (timeoutWasActive && !newMember.communicationDisabledUntilTimestamp) {
      kotboEventBus.publish('sanction:revoked', {
        guildId: newMember.guild.id,
        targetId: newMember.id,
        targetTag: newMember.user.tag,
        moderatorId: '',
        type: 'UNTIMEOUT',
        sanctionId: null,
        timestamp: Date.now(),
      });
    }

    const addedRoles = newMember.roles.cache
      .filter(r => !oldMember.roles.cache.has(r.id))
      .map(r => r.id);
    const removedRoles = oldMember.roles.cache
      .filter(r => !newMember.roles.cache.has(r.id))
      .map(r => r.id);

    const nicknameChanged = oldMember.nickname !== newMember.nickname;
    const rolesChanged = addedRoles.length > 0 || removedRoles.length > 0;
    const isBoosting = !oldMember.premiumSince && !!newMember.premiumSince;

    if (!nicknameChanged && !rolesChanged && !isBoosting) return;

    kotboEventBus.publish('member:update', {
      guildId: newMember.guild.id,
      userId: newMember.id,
      oldNickname: oldMember.nickname,
      newNickname: newMember.nickname,
      addedRoles,
      removedRoles,
      isBoosting,
      timestamp: Date.now(),
    });
  });

  // ── GuildBanAdd / GuildBanRemove ──────────────────────────────
  client.on(Events.GuildBanAdd, (ban) => {
    const now = Date.now();
    if (recentBans.size > 500) pruneRecentBans(now);
    recentBans.set(`${ban.guild.id}:${ban.user.id}`, now);
  });

  client.on(Events.GuildBanRemove, (ban) => {
    const key = `${ban.guild.id}:${ban.user.id}`;
    const bannedAt = recentBans.get(key);
    recentBans.delete(key);
    // Un débannissement moins d'une minute après le bannissement est traité
    // comme un softban : un vrai retour sur sanction aussi rapide est rare, et
    // le manquer coûte moins qu'annoncer une levée à chaque softban.
    if (bannedAt !== undefined && Date.now() - bannedAt <= SOFTBAN_WINDOW_MS) return;

    kotboEventBus.publish('sanction:revoked', {
      guildId: ban.guild.id,
      targetId: ban.user.id,
      targetTag: ban.user.tag,
      moderatorId: '',
      type: 'UNBAN',
      sanctionId: null,
      timestamp: Date.now(),
    });
  });

  // ── MessageReactionAdd ────────────────────────────────────────
  client.on(Events.MessageReactionAdd, (reaction, user) => {
    if (!reaction.message.guildId) return;
    if (user.bot) return;

    kotboEventBus.publish('reaction:add', {
      guildId: reaction.message.guildId,
      channelId: reaction.message.channelId,
      userId: user.id,
      messageId: reaction.message.id,
      emoji: reaction.emoji.name ?? reaction.emoji.id ?? '?',
      // Discord compte déjà la réaction ajoutée.
      ...(typeof reaction.count === 'number' ? { before: reaction.count - 1, after: reaction.count } : {}),
      timestamp: Date.now(),
    });
  });

  // ── ChannelCreate ─────────────────────────────────────────────
  client.on(Events.ChannelCreate, (channel) => {
    if (!channel.guildId) return;

    kotboEventBus.publish('channel:create', {
      guildId: channel.guildId,
      channelId: channel.id,
      channelName: channel.name,
      channelType: channel.type,
      timestamp: Date.now(),
    });
  });

  // ── ChannelDelete ─────────────────────────────────────────────
  client.on(Events.ChannelDelete, (channel) => {
    if (!('guildId' in channel) || !channel.guildId) return;

    kotboEventBus.publish('channel:delete', {
      guildId: channel.guildId,
      channelId: channel.id,
      channelName: 'name' in channel ? channel.name : 'unknown',
      channelType: channel.type,
      timestamp: Date.now(),
    });
  });

  // ── RoleCreate ────────────────────────────────────────────────
  client.on(Events.GuildRoleCreate, (role) => {
    kotboEventBus.publish('role:create', {
      guildId: role.guild.id,
      roleId: role.id,
      roleName: role.name,
      timestamp: Date.now(),
    });
  });

  // ── RoleDelete ────────────────────────────────────────────────
  client.on(Events.GuildRoleDelete, (role) => {
    kotboEventBus.publish('role:delete', {
      guildId: role.guild.id,
      roleId: role.id,
      roleName: role.name,
      timestamp: Date.now(),
    });
  });

  logger.info('EventBus', 'Bridge Discord -> KotboEventBus enregistre.');
}
