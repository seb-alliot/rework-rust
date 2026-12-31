import { type Guild, type GuildMember } from 'discord.js';
import { Prisma } from '@prisma/client';
import prisma from '../../utils/db.js';
import { upsertRetryingRace } from '../../utils/upsertRetry.js';
import { kotboEventBus } from '@kotbo/core';
import { resolveMemberAvatarUrl } from './memberIdentityService.js';
import { extractPrimaryGuildTag } from '../core/serverTagService.js';
import { compareAndRecordIdentityChanges } from './memberHistoryService.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

type MemberProfileSnapshot = {
  guildId: string;
  userId: string;
  userTag?: string | null;
  username?: string | null;
  globalName?: string | null;
  displayName?: string | null;
  avatarUrl?: string | null;
  bannerUrl?: string | null;
  accentColor?: number | null;
  locale?: string | null;
  isBot?: boolean;
  accountCreatedAt?: Date | null;
  guildJoinedAt?: Date | null;
  guildLeftAt?: Date | null;
  lastSeenAt?: Date | null;
  lastMessageAt?: Date | null;
  lastMessageChannelId?: string | null;
  messageCountDelta?: number;
  voiceSessionCountDelta?: number;
  voiceTimeSecondsDelta?: number;
  voiceLastChannelId?: string | null;
  voiceLastJoinedAt?: Date | null;
  voiceLastLeftAt?: Date | null;
  rolesSnapshot?: string[];
  primaryGuildId?: string | null;
  primaryGuildTag?: string | null;
  primaryGuildBadge?: string | null;
  primaryGuildUpdatedAt?: Date | null;
};

async function upsertMemberProfile(snapshot: MemberProfileSnapshot): Promise<void> {
  const now = new Date();
  const nextRolesSnapshot = snapshot.rolesSnapshot ?? [];

  const updateData: Prisma.MemberProfileUpdateInput = {
    userTag: snapshot.userTag ?? undefined,
    username: snapshot.username ?? undefined,
    globalName: snapshot.globalName ?? undefined,
    displayName: snapshot.displayName ?? undefined,
    avatarUrl: snapshot.avatarUrl ?? undefined,
    bannerUrl: snapshot.bannerUrl ?? undefined,
    accentColor: snapshot.accentColor ?? undefined,
    locale: snapshot.locale ?? undefined,
    isBot: snapshot.isBot ?? undefined,
    accountCreatedAt: snapshot.accountCreatedAt ?? undefined,
    guildJoinedAt: snapshot.guildJoinedAt ?? undefined,
    // `null` efface la date de départ, `undefined` n'y touche pas. Réduire les
    // deux à `undefined` laissait « parti » un membre revenu sur le serveur.
    guildLeftAt: snapshot.guildLeftAt,
    lastSeenAt: snapshot.lastSeenAt ?? now,
    lastMessageAt: snapshot.lastMessageAt ?? undefined,
    lastMessageChannelId: snapshot.lastMessageChannelId ?? undefined,
    voiceLastChannelId: snapshot.voiceLastChannelId ?? undefined,
    voiceLastJoinedAt: snapshot.voiceLastJoinedAt ?? undefined,
    voiceLastLeftAt: snapshot.voiceLastLeftAt ?? undefined,
    rolesSnapshot: nextRolesSnapshot,
    ...(snapshot.primaryGuildId !== undefined ? { primaryGuildId: snapshot.primaryGuildId } : {}),
    ...(snapshot.primaryGuildTag !== undefined ? { primaryGuildTag: snapshot.primaryGuildTag } : {}),
    ...(snapshot.primaryGuildBadge !== undefined ? { primaryGuildBadge: snapshot.primaryGuildBadge } : {}),
    ...(snapshot.primaryGuildUpdatedAt !== undefined ? { primaryGuildUpdatedAt: snapshot.primaryGuildUpdatedAt } : {}),
  };

  if (snapshot.messageCountDelta && snapshot.messageCountDelta > 0) {
    updateData.messageCount = { increment: snapshot.messageCountDelta };
  }

  if (snapshot.voiceSessionCountDelta && snapshot.voiceSessionCountDelta > 0) {
    updateData.voiceSessionCount = { increment: snapshot.voiceSessionCountDelta };
  }

  if (snapshot.voiceTimeSecondsDelta && snapshot.voiceTimeSecondsDelta > 0) {
    updateData.voiceTimeSeconds = { increment: snapshot.voiceTimeSecondsDelta };
  }

  try {
    const existing = await prisma.memberProfile.findUnique({
      where: {
        guildId_userId: {
          guildId: snapshot.guildId,
          userId: snapshot.userId,
        },
      },
      select: {
        username: true,
        displayName: true,
        avatarUrl: true,
        bio: true,
        primaryGuildTag: true,
      },
    }).catch(() => null);

    if (existing) {
      void compareAndRecordIdentityChanges(
        snapshot.guildId,
        snapshot.userId,
        {
          username: existing.username,
          displayName: existing.displayName,
          avatarUrl: existing.avatarUrl,
          bio: existing.bio,
          primaryGuildTag: existing.primaryGuildTag,
        },
        {
          username: snapshot.username ?? existing.username,
          displayName: snapshot.displayName ?? existing.displayName,
          avatarUrl: snapshot.avatarUrl ?? existing.avatarUrl,
          primaryGuildTag: snapshot.primaryGuildTag !== undefined ? snapshot.primaryGuildTag : existing.primaryGuildTag,
        },
      ).catch(() => {});
    }

    const saved = await upsertRetryingRace(() => prisma.memberProfile.upsert({
      where: {
        guildId_userId: {
          guildId: snapshot.guildId,
          userId: snapshot.userId,
        },
      },
      select: { messageCount: true, voiceTimeSeconds: true },
      create: {
        guildId: snapshot.guildId,
        userId: snapshot.userId,
        userTag: snapshot.userTag ?? null,
        username: snapshot.username ?? null,
        globalName: snapshot.globalName ?? null,
        displayName: snapshot.displayName ?? null,
        avatarUrl: snapshot.avatarUrl ?? null,
        bannerUrl: snapshot.bannerUrl ?? null,
        accentColor: snapshot.accentColor ?? null,
        locale: snapshot.locale ?? null,
        isBot: snapshot.isBot ?? false,
        accountCreatedAt: snapshot.accountCreatedAt ?? null,
        guildJoinedAt: snapshot.guildJoinedAt ?? null,
        guildLeftAt: snapshot.guildLeftAt ?? null,
        lastSeenAt: snapshot.lastSeenAt ?? now,
        lastMessageAt: snapshot.lastMessageAt ?? null,
        lastMessageChannelId: snapshot.lastMessageChannelId ?? null,
        messageCount: snapshot.messageCountDelta && snapshot.messageCountDelta > 0 ? snapshot.messageCountDelta : 0,
        voiceSessionCount: snapshot.voiceSessionCountDelta && snapshot.voiceSessionCountDelta > 0 ? snapshot.voiceSessionCountDelta : 0,
        voiceTimeSeconds: snapshot.voiceTimeSecondsDelta && snapshot.voiceTimeSecondsDelta > 0 ? snapshot.voiceTimeSecondsDelta : 0,
        voiceLastChannelId: snapshot.voiceLastChannelId ?? null,
        voiceLastJoinedAt: snapshot.voiceLastJoinedAt ?? null,
        voiceLastLeftAt: snapshot.voiceLastLeftAt ?? null,
        rolesSnapshot: nextRolesSnapshot,
        primaryGuildId: snapshot.primaryGuildId ?? null,
        primaryGuildTag: snapshot.primaryGuildTag ?? null,
        primaryGuildBadge: snapshot.primaryGuildBadge ?? null,
        primaryGuildUpdatedAt: snapshot.primaryGuildUpdatedAt ?? null,
      },
      update: updateData,
    }));
    publishActivityCounted(snapshot.guildId, snapshot.userId, saved, {
      messages: snapshot.messageCountDelta,
      voiceSeconds: snapshot.voiceTimeSecondsDelta,
    });
  } catch (err: unknown) {
    // Defensive: if DB schema is not in sync with Prisma (missing columns), avoid crashing the whole flow.
    // Log the error and continue. Migration should be applied to fix the root cause.
    try {
      const { logger } = await import('../../utils/logger.js');
      logger.error('MemberProfile', `Upsert failed for ${snapshot.guildId}/${snapshot.userId}: ${String(err)}`);
    } catch { /* ignored */ }
    return;
  }
}

export async function touchMemberProfileFromMember(member: GuildMember): Promise<void> {
  const tag = extractPrimaryGuildTag(member.user);
  await upsertMemberProfile({
    guildId: member.guild.id,
    userId: member.id,
    userTag: member.user.tag,
    username: member.user.username,
    globalName: member.user.globalName,
    displayName: member.displayName,
    avatarUrl: resolveMemberAvatarUrl(member, 256),
    bannerUrl: null,
    accentColor: member.user.accentColor,
    locale: null,
    isBot: member.user.bot,
    accountCreatedAt: member.user.createdAt,
    guildJoinedAt: member.joinedAt ?? null,
    guildLeftAt: null,
    lastSeenAt: new Date(),
    rolesSnapshot: [...member.roles.cache.keys()].filter((roleId) => roleId !== member.guild.id),
    primaryGuildId: tag?.guildId ?? null,
    primaryGuildTag: tag?.tag ?? null,
    primaryGuildBadge: tag?.badge ?? null,
    primaryGuildUpdatedAt: new Date(),
  });
}

/**
 * Publie l'avant et l'après des cumuls qu'une écriture de la fiche vient de
 * faire avancer : les déclencheurs « N messages » et « N heures de vocal »
 * partent quand leur palier tombe entre les deux. Le vocal part en heures.
 */
function publishActivityCounted(
  guildId: string,
  userId: string,
  saved: { messageCount: number; voiceTimeSeconds: number },
  deltas: { messages?: number; voiceSeconds?: number },
): void {
  const timestamp = Date.now();
  if (deltas.messages && deltas.messages > 0) {
    kotboEventBus.publish('member:messages-counted', {
      guildId, userId, before: saved.messageCount - deltas.messages, after: saved.messageCount, timestamp,
    });
  }
  if (deltas.voiceSeconds && deltas.voiceSeconds > 0) {
    kotboEventBus.publish('member:voice-counted', {
      guildId, userId, before: (saved.voiceTimeSeconds - deltas.voiceSeconds) / 3600, after: saved.voiceTimeSeconds / 3600, timestamp,
    });
  }
}

export async function getMemberCaseFooterLabel(guild: Guild, userId: string, locale?: BotLocale): Promise<string> {
  const profile = await prisma.memberProfile.findUnique({
    where: {
      guildId_userId: {
        guildId: guild.id,
        userId,
      },
    },
  });

  return profile?.userTag ?? m.y4_memberCase_user_fallback({ id: userId }, { locale: locale ?? await resolveGuildLocale(guild.id, guild.preferredLocale) });
}
