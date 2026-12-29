import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import { DiscordAPIError, RESTJSONErrorCodes, type Guild, type GuildMember, Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { resolveViewTimezone } from '../../../utils/timezone.js';

import { getGuildName, pushAudit, type FeatureAccessMap } from '../../shared.js';

import { auditUserOf, fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from './featureGate.js';
declare module 'hono' {
  interface ContextVariableMap {
    memberFeatureAccess: FeatureAccessMap;
  }
}

export function createMembersRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  /**
   * Carte des droits par section. Calculée sur l'accès réel et non élevé :
   * elle est mise en cache pour toutes les fonctionnalités (voir guildGate).
   */
  const loadFeatureAccess = createMiddleware(async (c, next) => {
    c.set('memberFeatureAccess', await getCachedFeatureAccess(client, c.req.param('guildId')!, c.var.access, c.var.dashboardUser.userId));
    await next();
  });
  const gate = [...guildRoute(client), loadFeatureAccess] as const;

  // 4. Invitations : lecture avec la section Membres, écriture avec la modération.
  const invitationsAccess = createMiddleware(async (c, next) => {
    const access = c.var.effectiveAccess;
    const featureAccess = c.var.memberFeatureAccess;
    if (c.req.method === 'GET') {
      if (!access.canManageSettings && !featureAccess?.members?.canView) return send(c, { error: 'Accès refusé' }, 403);
    } else {
      const canModerate = access.canModerateContent || access.canManageSettings || featureAccess?.members?.canModerate;
      if (!canModerate) return send(c, { error: 'Action non autorisée. Modération requise.' }, 403);
    }
    await next();
  });
  const invitationsGate = [...gate, invitationsAccess] as const;

  // PUT /api/dashboard/guilds/:guildId/invitations/:code/source
  // PUT /api/dashboard/guilds/:guildId/invitations/:code/suspend
  // DELETE /api/dashboard/guilds/:guildId/invitations/:code
  // POST /api/dashboard/guilds/:guildId/invitations/:code/purge
  router.on(['GET', 'PUT', 'POST', 'DELETE'], [`${base}/invitations/:code`, `${base}/invitations/:code/:sub{source|suspend|purge}`], ...invitationsGate, async (c) => {
    const method = c.req.method;
    const sub = c.req.param('sub');
    const guildId = c.req.param('guildId')!;
    const auditUser = auditUserOf(c);
    const code = c.req.param('code');
    if (!isValidInviteCode(code)) {
      return send(c, { error: "Code d'invitation invalide" }, 400);
    }

    // GET /api/dashboard/guilds/:guildId/invitations/:code
    if (method === 'GET' && !sub) {
      try {
        const invite = await prisma.guildInvite.findUnique({
          where: { code },
        });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        // Bornée : la valeur pilote une boucle par jour plus bas.
        const days = Math.min(365, Math.max(1, Math.floor(Number((c.req.query('days') ?? null)) || 30)));

        const now = new Date();
        const startDate = new Date();
        startDate.setDate(now.getDate() - days + 1);
        startDate.setHours(0, 0, 0, 0);

        const periodJoins = await prisma.memberInvite.findMany({
          where: {
            guildId,
            inviteCode: code,
            joinedAt: { gte: startDate },
          },
        });

        const totalJoined = periodJoins.length;
        const totalLeft = periodJoins.filter((j) => j.leftAt !== null).length;
        const totalStayed = totalJoined - totalLeft;

        const countsByDate = new Map<string, number>();
        for (const join of periodJoins) {
          const dateKey = join.joinedAt.toISOString().slice(0, 10);
          countsByDate.set(dateKey, (countsByDate.get(dateKey) || 0) + 1);
        }

        const labels: string[] = [];
        const counts: number[] = [];
        for (let i = 0; i < days; i++) {
          const d = new Date(startDate);
          d.setDate(startDate.getDate() + i);
          const dateKey = d.toISOString().slice(0, 10);
          labels.push(dateKey);
          counts.push(countsByDate.get(dateKey) || 0);
        }

        const joins = await prisma.memberInvite.findMany({
          where: { guildId, inviteCode: code },
          orderBy: { joinedAt: 'desc' },
        });

        // Arrivées et départs jour par jour, sur la période et celle d'avant
        // (même longueur) : les courbes de la fiche, comparaison en pointillé.
        const dayIndex = (date: Date, from: Date) => Math.floor((date.getTime() - from.getTime()) / 86_400_000);
        const previousStart = new Date(startDate.getTime() - days * 86_400_000);
        const perDay = (dates: Array<Date | null>, from: Date) => {
          const out = new Array<number>(days).fill(0);
          for (const date of dates) {
            if (!date) continue;
            const i = dayIndex(date, from);
            if (i >= 0 && i < days) out[i] += 1;
          }
          return out;
        };
        const series = {
          departures: perDay(joins.map((j) => j.leftAt), startDate),
          previousArrivals: perDay(joins.map((j) => j.joinedAt), previousStart),
          previousDepartures: perDay(joins.map((j) => j.leftAt), previousStart),
        };

        const userIds = joins.map((j) => j.userId);
        const profiles = await prisma.memberProfile.findMany({
          where: { guildId, userId: { in: userIds } },
        });
        const profileMap = new Map(profiles.map((p) => [p.userId, p]));

        const enrichedJoins = joins.map((j) => {
          const p = profileMap.get(j.userId);
          return {
            userId: j.userId,
            userTag: p?.username || p?.userTag || `Utilisateur ${j.userId}`,
            joinedAt: j.joinedAt,
            leftAt: j.leftAt,
            avatarUrl: p?.avatarUrl || null,
            accountCreatedAt: p?.accountCreatedAt || null,
            messageCount: p?.messageCount ?? 0,
            ghostStatus: p?.ghostStatus || null,
            isBot: p?.isBot ?? false,
          };
        });

        // Blocs analytiques calculés sur tout l'historique du code, pas
        // seulement la période affichée : la rétention à 30 jours n'a pas de
        // sens si on tronque les arrivées à la fenêtre courante.
        const { getInviteInsights } = await import('../../../services/analytics/inviteDetailService.js');
        const timezone = await resolveViewTimezone((c.req.query('tz') ?? null), guildId);
        const insights = await getInviteInsights(guildId, code, joins, labels, counts, timezone);

        // Renvoie vers la fiche serveur : cette invitation est-elle celle par défaut ?
        const { resolveDefaultInvite } = await import('../../../services/analytics/serverProfileService.js');
        const defaultInvite = await resolveDefaultInvite(client, guildId).catch(() => null);
        const guild = client.guilds.cache.get(guildId);
        const serverBannerUrl = guild?.bannerURL({ size: 1024 })
          ?? guild?.discoverySplashURL({ size: 1024 })
          ?? guild?.splashURL({ size: 1024 })
          ?? null;

        return send(c, {
          invite,
          serverBannerUrl,
          defaultInvite: defaultInvite ? { ...defaultInvite, isThis: defaultInvite.code === code } : null,
          trend: {
            totalJoined,
            totalLeft,
            totalStayed,
            labels,
            counts,
            ...series,
          },
          joins: enrichedJoins,
          ...insights,
        });
      } catch (err) {
        logger.error('InvitationsAPI', `Error fetching invite details for ${code}:`, err);
        return fail(c, err, "Erreur lors de la récupération des détails de l'invitation", 'InvitationsAPI');
      }
    }

    // PUT /api/dashboard/guilds/:guildId/invitations/:code/source
    if (method === 'PUT' && sub === 'source' && true) {
      try {
        const body = await readBody<{ sourceLabel?: string | null }>(c);
        if (!body || (body.sourceLabel !== null && typeof body.sourceLabel !== 'string')) {
          return send(c, { error: 'Nom de provenance invalide' }, 400);
        }

        const sourceLabel = body.sourceLabel?.trim() || null;
        if (sourceLabel && sourceLabel.length > 60) {
          return send(c, { error: 'Le nom de provenance est limité à 60 caractères' }, 400);
        }

        const invite = await prisma.guildInvite.findUnique({ where: { code } });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        const updatedInvite = await prisma.guildInvite.update({
          where: { code },
          data: { sourceLabel },
        });

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Provenance invitation',
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Settings',
          details: sourceLabel
            ? `L'invitation ${code} est maintenant attribuée à la provenance « ${sourceLabel} ».`
            : `La provenance de l'invitation ${code} a été retirée.`,
          channelId: null,
        });

        return send(c, { ok: true, invite: updatedInvite });
      } catch (err) {
        logger.error('InvitationsAPI', `Error updating invite source for ${code}:`, err);
        return fail(c, err, "Erreur lors de la modification de la provenance", 'InvitationsAPI');
      }
    }

    // PUT /api/dashboard/guilds/:guildId/invitations/:code/suspend
    if (sub === 'suspend') {
      if (method === 'PUT') {
        try {
          const body = await readBody<{ suspended: boolean }>(c);
          const suspended = !!body?.suspended;

          const invite = await prisma.guildInvite.findUnique({
            where: { code },
          });
          if (!invite || invite.guildId !== guildId) {
            return send(c, { error: 'Invitation introuvable' }, 404);
          }

          const updatedInvite = await prisma.guildInvite.update({
            where: { code },
            data: { isSuspended: suspended },
          });

          await pushAudit(guildId, {
            user: auditUser,
            action: suspended ? 'Suspension invitation' : 'Restauration invitation',
            context: getGuildName(client, guildId),
            module: 'Invitations',
            eventType: 'Manuel',
            details: `L'invitation ${code} a été ${suspended ? 'suspendue' : 'restaurée'}.`,
            channelId: null,
          });

          return send(c, { ok: true, invite: updatedInvite });
        } catch (err) {
          logger.error('InvitationsAPI', `Error toggling invite suspension for ${code}:`, err);
          return fail(c, err, "Erreur lors de la modification de l'invitation", 'InvitationsAPI');
        }
      }
    }

    // DELETE /api/dashboard/guilds/:guildId/invitations/:code
    if (method === 'DELETE' && !sub) {
      try {
        const invite = await prisma.guildInvite.findUnique({
          where: { code },
        });
        if (!invite || invite.guildId !== guildId) {
          return send(c, { error: 'Invitation introuvable' }, 404);
        }

        const updatedInvite = await prisma.guildInvite.update({
          where: { code },
          data: { isDeleted: true },
        });

        const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        if (discordGuild) {
          const discordInvites = await discordGuild.invites.fetch().catch(() => null);
          const discordInvite = discordInvites?.get(code);
          if (discordInvite) {
            await discordInvite.delete('Supprimée via le dashboard Kotbo').catch(() => null);
          }
        }

        await pushAudit(guildId, {
          user: auditUser,
          action: 'Suppression invitation',
          context: getGuildName(client, guildId),
          module: 'Invitations',
          eventType: 'Manuel',
          details: `L'invitation ${code} a été marquée comme supprimée.`,
          channelId: null,
        });

        return send(c, { ok: true, invite: updatedInvite });
      } catch (err) {
        logger.error('InvitationsAPI', `Error deleting invite ${code}:`, err);
        return fail(c, err, "Erreur lors de la suppression de l'invitation", 'InvitationsAPI');
      }
    }

    // POST /api/dashboard/guilds/:guildId/invitations/:code/purge
    if (sub === 'purge') {
      if (method === 'POST') {
        try {
          const invite = await prisma.guildInvite.findUnique({
            where: { code },
          });
          if (!invite || invite.guildId !== guildId) {
            return send(c, { error: 'Invitation introuvable' }, 404);
          }

          const discordGuild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
          if (!discordGuild) {
            return send(c, { error: 'Serveur Discord introuvable' }, 404);
          }

          const activeJoins = await prisma.memberInvite.findMany({
            where: {
              guildId,
              inviteCode: code,
              leftAt: null,
            },
          });

          const { purgedCount, failedCount } = await kickJoinedMembers(
            discordGuild,
            activeJoins,
            `Purge de l'invitation ${code} par ${auditUser}`,
          );

          await pushAudit(guildId, {
            user: auditUser,
            action: 'Purge invitation',
            context: getGuildName(client, guildId),
            module: 'Invitations',
            eventType: 'Manuel',
            details: `Purge de l'invitation ${code} : ${purgedCount} membre(s) exclu(s)${failedCount > 0 ? `, ${failedCount} échec(s)` : ''}.`,
            channelId: null,
          });

          return send(c, { ok: true, purgedCount, failedCount });
        } catch (err) {
          logger.error('InvitationsAPI', `Error purging invite ${code}:`, err);
          return fail(c, err, "Erreur lors de la purge de l'invitation", 'InvitationsAPI');
        }
      }
    }
    return send(c, { error: 'Route introuvable' }, 404);
  });

  return router;
}

/**
 * Expulse un à un (API limitée en débit) les membres arrivés par `joins`, puis
 * marque partis d'un seul UPDATE ceux qui sont réellement sortis : expulsés, ou
 * déjà absents. Un membre épargné ou dont l'expulsion échoue reste présent, il
 * n'est ni compté ni marqué.
 */
async function kickJoinedMembers(
  guild: Guild,
  joins: Array<{ id: string; userId: string }>,
  reason: string,
  spare: (member: GuildMember) => boolean = () => false,
): Promise<{ purgedCount: number; failedCount: number }> {
  const now = new Date();
  const leftJoinIds: string[] = [];
  let purgedCount = 0;
  let failedCount = 0;
  for (const join of joins) {
    // Seul « Unknown Member » prouve un départ : une panne ou un délai dépassé
    // laisse le membre en place, compté en échec.
    const member = await guild.members.fetch(join.userId).catch((e: unknown) => {
      if (e instanceof DiscordAPIError && e.code === RESTJSONErrorCodes.UnknownMember) return null;
      logger.warn('InvitationsAPI', `Failed to fetch member ${join.userId}:`, e);
      return undefined;
    });
    if (member === undefined) {
      failedCount++;
      continue;
    }
    if (member) {
      if (spare(member)) continue;
      const kicked = await member.kick(reason).then(() => true, (e) => {
        logger.warn('InvitationsAPI', `Failed to kick member ${join.userId}:`, e);
        return false;
      });
      if (!kicked) {
        failedCount++;
        continue;
      }
      purgedCount++;
    }
    leftJoinIds.push(join.id);
  }
  if (leftJoinIds.length > 0) {
    await prisma.memberInvite.updateMany({ where: { id: { in: leftJoinIds } }, data: { leftAt: now } });
  }
  return { purgedCount, failedCount };
}

function isValidInviteCode(code: string): boolean {
  return /^[a-zA-Z0-9_-]{2,20}$/.test(code);
}
