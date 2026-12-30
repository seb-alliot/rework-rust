import { Client, TextChannel } from 'discord.js';
import { Hono, type Context } from 'hono';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import prisma from '../../utils/db.js';
import { refreshGuildOwnership } from '../../utils/guildOwnership.js';
import { getQueryStats, isReadReplicaConfigured, resetQueryStats } from '../../observability/queryMetrics.js';
import { cache } from '../../utils/cache.js';
import { logger } from '../../utils/logger.js';
import { revokeCodeAccess } from '../../utils/activation.js';
import { announceAccessRevoked } from '../../services/system/accessService.js';
import { INVITE_SOURCE, recordBotInvite, tagInviteSource } from '../../services/analytics/inviteService.js';
import {
  PLAN_KEYS,
  PLAN_REGISTRY,
  TRIAL_DAYS,
  normalizePlanKey,
} from '@kotbo/contracts';
import { invalidatePlan } from '../../services/system/planService.js';
import { isBillingEnabled } from '../../services/billing/stripeService.js';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const servicePath = path.resolve(__dirname, '../../services/analytics/messageScraperService.js');
const guildDataSyncServicePath = path.resolve(__dirname, '../../services/analytics/guildDataSyncService.js');
import { verifyAuthHeaders, resolveAdminAccess, collectShardSnapshots, collectShardGuilds, loadShardingConfig, saveShardingConfig, requestContainerRestart, requestShardRespawn, getGuildName, ShardSnapshot, ShardingMode, ShardingConfig, splitPath } from '../shared.js';
import { getKnownGuildNames } from '../../services/core/serverTagService.js';
import {
  getModuleActivationStats,
  getModuleUsageStats,
  getModulePerformanceStats,
  getModuleStatsSummary,
  KOTBO_MODULES,
  type KotboModule,
} from '../../services/analytics/moduleStatsService.js';
import {
  markBroadcastMediaUsed,
} from '../../services/system/broadcastMediaService.js';
import {
  BroadcastValidationError,
  NO_BROADCAST_SOURCE_MESSAGE,
  countBroadcastGuilds,
  deliverBroadcastViaSource,
  finalizeBroadcast,
  getBroadcastSourceConfig,
  getBroadcastSources,
  getBroadcastSourceForGuild,
  getPollResults,
  invalidateGuildSubscriptionCache,
  normalizeBroadcastContent,
  notifyBroadcastToDashboardUsers,
  setBroadcastSourceConfig,
  sourceModeConflict,
  subscribeAllGuildsToBroadcastSource,
  subscribeGuildToBroadcastSource,
  validateBroadcastSourceChannel,
  type BroadcastChannelPref,
  type BroadcastTarget,
  type BroadcastTranslations,
} from '../../services/system/broadcastService.js';
import {
  recordAdminAudit,
  type AdminAuditEntry,
} from '../../services/system/adminAuditService.js';
import { ensureAdminHealthSampling, getAdminHealthSeries } from '../../services/system/adminHealthService.js';
import { collectUserData } from '../../services/system/gdprExportService.js';
import { buildGdprZip } from '../../services/system/gdprZip.js';
import {
  getErrorStats,
  resolveErrorGroup,
} from '../../services/system/botErrorLogService.js';
import { markErrorResolved, reopenError } from '../../services/system/errorResolutionService.js';
import botPackageJson from '../../../package.json';
import { listLinkedGroups } from '../../services/moderation/adminLinkedAccountsService.js';
import { MIN_TEXT_LENGTH, parseMessageQuery, searchMessagesEverywhere } from '../../services/analytics/adminMessageSearchService.js';
import { MIN_USER_QUERY_LENGTH, searchUsersEverywhere } from '../../services/analytics/adminUserSearchService.js';
import { handleAdminInsightRoutes } from './admin/insights.js';
import { handleAdminAchievementRoutes } from './admin/achievements.js';
import { handleAdminWrappedRoutes } from './admin/wrapped.js';
import { handleAdminWrappedAnnounceRoutes } from './admin/wrappedAnnounce.js';
import { handleAdminAegisTrainingRoutes } from './admin/aegisTraining.js';
import { handleAdminSupportServerRoutes } from './admin/supportServer.js';
import { parseBotStatus } from '../../services/system/botPresence.js';
import { loadBotStatus, saveBotStatus } from '../../services/system/botPresenceService.js';

import { fail, readBody, requestIp, send } from '../hono/dashboard/kit.js';

const reply = (c: Context, status: number, data: unknown) => send(c, data, status);
const BOT_VERSION: string = botPackageJson.version;
/**
 * `readJsonBody` refuse (415) toute requête sans Content-Type JSON. Les endpoints
 * dont le corps est facultatif s'en servent pour ne le lire que s'il existe, et
 * rester compatibles avec les appels historiques sans corps.
 */
/** Corps accepte par `POST /api/admin/broadcast` et par les modeles d'annonce. */
interface BroadcastRequestBody {
  title?: string;
  message: string;
  color?: string;
  thumbnailUrl?: string;
  imageUrl?: string;
  footerText?: string;
  target?: BroadcastTarget;
  targetGuilds?: string[];
  channelPref?: BroadcastChannelPref;
  pollOptions?: string[];
  pollClosesAt?: string;
  feedbackLabel?: string;
  translations?: BroadcastTranslations;
  dryRun?: boolean;
  /** ISO 8601. Present = annonce programmee au lieu d'un envoi immediat. */
  scheduledAt?: string;
}

export async function handleAdminRoutes(
  c: Context,
  parts: string[],
  url: URL,
  client: Client
): Promise<Response | null> {
  const method = c.req.method;

  if (parts[0] !== 'api' || parts[1] !== 'admin') {
    return null;
  }

  const user = await verifyAuthHeaders(c.req.header('authorization'), c.req.header('cookie'));
  if (!user) {
    return reply(c, 401, { error: 'Non authentifié' });

  }

  // Verification 1: Is bot admin (needed for all /api/admin endpoints)
  const isBotAdmin = await resolveAdminAccess(client, user.userId);
  if (!isBotAdmin) {
    return reply(c, 403, { error: 'Accès administrateur requis' });

  }

  // Trace d'une action sensible, au nom de l'admin connecté et depuis son IP.
  const audit = (entry: Omit<AdminAuditEntry, 'actorId' | 'ip'>) =>
    recordAdminAudit({ ...entry, actorId: user.userId, ip: requestIp(c) });

  if (parts[2] === 'insights') {
    return handleAdminInsightRoutes(c, parts, url, client);
  }

  if (parts[2] === 'achievements') {
    return handleAdminAchievementRoutes(c, parts, client, user);
  }

  if (parts[2] === 'wrapped-announce') {
    return handleAdminWrappedAnnounceRoutes(c, parts, client, user);
  }

  if (parts[2] === 'wrapped') {
    return handleAdminWrappedRoutes(c, parts, client, user);
  }

  if (parts[2] === 'aegis') {
    return handleAdminAegisTrainingRoutes(c, parts, client, user);
  }

  if (parts[2] === 'support-server') {
    return handleAdminSupportServerRoutes(c, parts, url, client, user);
  }

  // GET /api/admin/health/series - Historique de sante pour les courbes
  if (parts[2] === 'health' && parts[3] === 'series' && method === 'GET') {
    try {
      ensureAdminHealthSampling(client);
      const minutes = Math.min(Math.max(Number(url.searchParams.get('minutes')) || 60, 5), 24 * 60);
      const points = Math.min(Math.max(Number(url.searchParams.get('points')) || 180, 20), 720);
      return reply(c, 200, getAdminHealthSeries(minutes, points));
    } catch (err) {
      logger.error('AdminAPI', 'GET admin health series error:', err);
      return fail(c, err, "Erreur lors du chargement de l'historique de santé", 'AdminAPI');
    }

  }

  // GET /api/admin/query-stats - Profil de cout des requetes Prisma
  //
  // Le profil est accumule en memoire par le process : il repart de zero a
  // chaque redemarrage, et seul le process interroge repond. C'est suffisant
  // ici (une seule instance du bot), mais l'hypothese cesserait de tenir avec
  // plusieurs instances derriere un repartiteur.
  if (parts[2] === 'query-stats' && parts.length === 3 && (method === 'GET' || method === 'DELETE')) {
    if (method === 'DELETE') {
      resetQueryStats();
      await audit({ action: 'query_stats.reset', summary: 'Profil des requêtes Prisma remis à zéro' });
      return reply(c, 200, { ok: true });

    }

    const limit = Math.min(Math.max(Number(url.searchParams.get('limit')) || 50, 1), 500);
    const entries = getQueryStats(limit);
    return reply(c, 200, {
      uptimeSeconds: Math.round(process.uptime()),
      readReplicaConfigured: isReadReplicaConfigured(),
      entries: entries.map((entry) => ({
        ...entry,
        avgMs: entry.count > 0 ? entry.totalMs / entry.count : 0,
      })),
    });

  }

  // GET /api/admin/linked-accounts - Groupes de doubles comptes, tous serveurs confondus
  if (parts[2] === 'linked-accounts' && parts.length === 3 && method === 'GET') {
    try {
      const status = url.searchParams.get('status');
      return reply(c, 200, await listLinkedGroups(client, {
        search: url.searchParams.get('search') || undefined,
        status: status === 'VALIDATED' || status === 'PENDING' ? status : undefined,
        minAccounts: Number(url.searchParams.get('minAccounts')) || undefined,
        offset: Number(url.searchParams.get('offset')) || 0,
        limit: Number(url.searchParams.get('limit')) || 30,
      }));
    } catch (err) {
      logger.error('AdminAPI', 'GET admin linked-accounts error:', err);
      return fail(c, err, 'Erreur lors du chargement des doubles comptes', 'AdminAPI');
    }

  }

  // GET /api/admin/users/search - Sur quels serveurs une personne se retrouve
  if (parts[2] === 'users' && parts[3] === 'search' && parts.length === 4 && method === 'GET') {
    const q = url.searchParams.get('q') ?? '';
    try {
      const result = await searchUsersEverywhere(client, q);
      if (!result) {
        return reply(c, 400, { error: `Saisis au moins ${MIN_USER_QUERY_LENGTH} caractères ou un identifiant Discord.` });
      }
      await audit({ action: 'user.search', summary: `Recherche d'une personne sur tous les serveurs : ${q.trim()}` });
      return reply(c, 200, result);
    } catch (err) {
      logger.error('AdminAPI', 'GET admin user search error:', err);
      return fail(c, err, 'Impossible de chercher cette personne. Réessaie.', 'AdminAPI');
    }
  }

  // GET /api/admin/messages/search - D'ou vient un message, tous serveurs confondus
  if (parts[2] === 'messages' && parts[3] === 'search' && parts.length === 4 && method === 'GET') {
    const query = parseMessageQuery(url.searchParams.get('q') ?? '');
    if (!query) {
      return reply(c, 400, { error: `Saisis au moins ${MIN_TEXT_LENGTH} caractères, un identifiant ou un lien de message.` });
    }
    const offset = Math.max(Math.floor(Number(url.searchParams.get('offset')) || 0), 0);
    try {
      // Lire des messages de tous les serveurs est sensible : chaque recherche est tracee.
      if (offset === 0) {
        await audit({
          action: 'message.search',
          summary: `Recherche de messages sur tous les serveurs : ${url.searchParams.get('q')?.trim()}`,
        });
      }
      return reply(c, 200, await searchMessagesEverywhere(client, query, offset));
    } catch (err) {
      logger.error('AdminAPI', 'GET admin message search error:', err);
      return fail(c, err, 'Impossible de chercher ce message. Réessaie.', 'AdminAPI');
    }

  }

  // GET /api/admin/stats
  if (parts[2] === 'stats' && parts.length === 3 && method === 'GET') {
    try {
      ensureAdminHealthSampling(client);
      const shardSnapshots = await collectShardSnapshots(client);
      const guilds = await collectShardGuilds(client);
      const guildCount = guilds.length;
      const userCount = guilds.reduce((acc: number, guild: { memberCount: number }) => acc + guild.memberCount, 0);
      const activeSanctions = await prisma.sanction.count({ where: { status: 'ACTIVE' } });

      return reply(c, 200, {
        guildCount,
        userCount,
        activeSanctions,
        uptime: Math.floor(process.uptime()),
        memoryUsage: process.memoryUsage(),
        shardCount: shardSnapshots.length,
        onlineShardCount: shardSnapshots.filter((snapshot) => snapshot.status !== 'offline').length,
        averageShardPing: shardSnapshots.length > 0
          ? Math.round(shardSnapshots.reduce((acc: number, snapshot: ShardSnapshot) => acc + snapshot.ping, 0) / shardSnapshots.length)
          : 0,
      });
    } catch (err) {
      logger.error('AdminAPI', 'Error fetching admin stats:', err);
      return fail(c, err, 'Erreur interne du serveur', 'AdminAPI');
    }

  }

  // GET /api/admin/stats/modules - Module statistics
  if (parts[2] === 'stats' && parts[3] === 'modules' && method === 'GET') {
    try {
      const guildId = url.searchParams.get('guildId') || undefined;
      const moduleNameRaw = url.searchParams.get('moduleName') || undefined;
      const moduleName = (moduleNameRaw && (KOTBO_MODULES as readonly string[]).includes(moduleNameRaw)) ? (moduleNameRaw as KotboModule) : undefined;
      const startDate = url.searchParams.get('startDate') || undefined;
      const endDate = url.searchParams.get('endDate') || undefined;
      const periodDays = url.searchParams.get('period') ? parseInt(url.searchParams.get('period')!) : 30;
      const summary = url.searchParams.get('summary') === 'true';

      if (summary) {
        const data = await getModuleStatsSummary({ guildId, periodDays });
        return reply(c, 200, data);
      } else {
        const [activation, usage, performance] = await Promise.all([
          getModuleActivationStats(guildId),
          getModuleUsageStats({ guildId, moduleName, startDate, endDate, periodDays }),
          getModulePerformanceStats({ guildId, moduleName, startDate, endDate, periodDays }),
        ]);

        return reply(c, 200, {
          modules: KOTBO_MODULES,
          activation,
          usage,
          performance,
        });
      }
    } catch (err) {
      logger.error('AdminAPI', 'Error fetching module stats:', err);
      return fail(c, err, 'Erreur interne du serveur', 'AdminAPI');
    }

  }

  // GET /api/admin/guilds
  if (parts[2] === 'guilds' && parts.length === 3 && method === 'GET') {
    try {
      const dbGuilds = await prisma.guild.findMany({
        select: {
          id: true,
          activationCode: true,
          plan: true,
          statsConfig: true,
          serverTemplateAppliedAt: true,
          serverTemplateAppliedBy: true,
          onboardingCompletedAt: true,
        }
      });
      const dbGuildsMap = new Map(dbGuilds.map((guild) => [guild.id, guild] as const));

      // Poids par serveur : images du site (fichiers sur disque) et sauvegardes (JSON en base).
      const [assetSizes, backupSizes] = await Promise.all([
        prisma.siteAsset.groupBy({ by: ['guildId'], _sum: { sizeBytes: true } }),
        prisma.serverBackup.groupBy({ by: ['guildId'], _sum: { sizeBytes: true } }),
      ]);
      const assetBytesById = new Map(assetSizes.map((r) => [r.guildId, r._sum.sizeBytes ?? 0] as const));
      const backupBytesById = new Map(backupSizes.map((r) => [r.guildId, r._sum.sizeBytes ?? 0] as const));

      const shardGuilds = await collectShardGuilds(client);
      interface ShardGuild {
        id: string;
        name: string;
        icon: string | null;
        memberCount: number;
        joinedAt: string | null;
        shardId: number;
      }
      const guilds = shardGuilds.map((g: ShardGuild) => {
        const dbGuild = dbGuildsMap.get(g.id);
        return {
          id: g.id,
          name: g.name,
          icon: g.icon,
          memberCount: g.memberCount,
          joinedAt: g.joinedAt,
          activationCode: dbGuild?.activationCode ?? null,
          plan: normalizePlanKey(dbGuild?.plan),
          statsConfig: dbGuild?.statsConfig ?? null,
          serverTemplateAppliedAt: dbGuild?.serverTemplateAppliedAt?.toISOString() ?? null,
          serverTemplateAppliedBy: dbGuild?.serverTemplateAppliedBy ?? null,
          onboardingCompletedAt: dbGuild?.onboardingCompletedAt?.toISOString() ?? null,
          shardId: g.shardId ?? 0,
          assetsBytes: assetBytesById.get(g.id) ?? 0,
          backupsBytes: backupBytesById.get(g.id) ?? 0,
        };
      });

      return reply(c, 200, { guilds });
    } catch (err) {
      logger.error('AdminAPI', 'Error listing admin guilds:', err);
      return fail(c, err, 'Erreur interne du serveur', 'AdminAPI');
    }

  }

  // Shards management
  if (parts[2] === 'shards') {
    // GET /api/admin/shards
    if (method === 'GET' && parts.length === 3) {
      try {
        const config = await loadShardingConfig();
        const shardSnapshots = await collectShardSnapshots(client);
        return reply(c, 200, {
          config,
          shards: shardSnapshots,
          onlineShardCount: shardSnapshots.filter((snapshot) => snapshot.status !== 'offline').length,
        });
      } catch (err) {
        logger.error('AdminAPI', 'Error loading shards config:', err);
        return fail(c, err, 'Erreur interne', 'AdminAPI');
      }

    }

    // POST /api/admin/shards/restart-all
    if (method === 'POST' && parts.length === 4 && parts[3] === 'restart-all') {
      await audit({
        action: 'shard.restart_all',
        targetType: 'container',
        summary: 'Redémarrage complet du conteneur demandé',
      });
      requestContainerRestart();
      return reply(c, 200, { ok: true, restart: 'container' });

    }

    // POST /api/admin/shards/:shardId/restart
    if (method === 'POST' && parts.length === 5 && parts[4] === 'restart') {
      const shardId = Number(parts[3]);
      if (!Number.isInteger(shardId) || shardId < 0) {
        return reply(c, 400, { error: 'Identifiant de shard invalide.' });

      }

      try {
        requestShardRespawn(shardId);
        await audit({
          action: 'shard.restart',
          targetType: 'shard',
          targetId: String(shardId),
          summary: `Redémarrage du shard #${shardId}`,
        });
        return reply(c, 200, { ok: true, restart: 'shard', targetShard: shardId });
      } catch (err) {
        // Le respawn ciblé a échoué : on retombe sur un redémarrage complet,
        // ce que l'audit doit refléter tel quel.
        await audit({
          action: 'shard.restart',
          targetType: 'shard',
          targetId: String(shardId),
          summary: `Redémarrage du shard #${shardId} impossible : redémarrage du conteneur à la place`,
          outcome: 'FAILED',
        });
        requestContainerRestart();
        return reply(c, 200, { ok: true, restart: 'container', targetShard: shardId });
      }

    }

    // POST /api/admin/shards/reconfigure
    if (method === 'POST' && parts.length === 4 && parts[3] === 'reconfigure') {
      try {
        const body = await readBody<{ mode?: ShardingMode; shardCount?: number }>(c);
        const nextMode: ShardingMode = body?.mode === 'fixed' ? 'fixed' : 'auto';
        const nextShardCount = Number(body?.shardCount);

        if (nextMode === 'fixed' && (!Number.isInteger(nextShardCount) || nextShardCount < 1)) {
          return reply(c, 400, { error: 'Un nombre de shards supérieur à zéro est requis en mode fixe.' });

        }

        const nextConfig: ShardingConfig = {
          mode: nextMode,
          shardCount: nextMode === 'fixed' ? nextShardCount : null,
        };

        await saveShardingConfig(nextConfig);
        const response = reply(c, 200, { ok: true, config: nextConfig, restartRequired: true });
        requestContainerRestart();
        return response;
      } catch (err) {
        logger.error('AdminAPI', 'Error reconfiguring shards:', err);
        return fail(c, err, 'Erreur lors de la reconfiguration', 'AdminAPI');
      }

    }
  }

  // Guild specific invite/leave
  if (parts[2] === 'guilds' && parts.length === 5 && (parts[4] === 'invite' || parts[4] === 'leave')) {
    const guildId = parts[3];

    let guildExists = false;
    // Check if guild exists across shards
    if (client.shard) {
      const results = await client.shard.broadcastEval<boolean, string>((c, id) => c.guilds.cache.has(id), { context: guildId });
      guildExists = results.some((r) => r);
    } else {
      guildExists = client.guilds.cache.has(guildId) || !!(await client.guilds.fetch(guildId).catch(() => null));
    }

    if (!guildExists) {
      return reply(c, 404, { error: 'Serveur introuvable' });

    }

    // POST /api/admin/guilds/:guildId/invite
    if (parts[4] === 'invite' && method === 'POST') {
      // Une invitation fait entrer un admin sur le serveur d'un client.
      const auditInvite = () => audit({
        action: 'guild.invite',
        targetType: 'guild',
        targetId: guildId,
        summary: 'Invitation de support créée (24 h, 1 utilisation)',
      });
      if (client.shard) {
        const results = await client.shard.broadcastEval<{ error?: string; url?: string; code?: string } | null, { guildId: string }>(async (shardClient, context) => {
          const guild = shardClient.guilds.cache.get(context.guildId);
          if (!guild) return null;
          const channel = guild.channels.cache.find(c => c.type === 0 && c.permissionsFor(shardClient.user!)?.has('CreateInstantInvite'));
          if (!channel) return { error: 'NO_CHANNEL' };
          try {
            if (channel && 'createInvite' in channel && typeof channel.createInvite === 'function') {
              const invite = await channel.createInvite({ maxAge: 86400, maxUses: 1 });
              return { url: invite.url, code: invite.code };
            }
            return { error: 'CREATE_FAILED' };
          } catch {
            return { error: 'CREATE_FAILED' };
          }
        }, { context: { guildId } });

        const result = results.find(r => r !== null);
        if (!result) {
          return reply(c, 404, { error: 'Serveur introuvable' });
        } else if (result.error === 'NO_CHANNEL') {
          return reply(c, 400, { error: 'Impossible de créer une invitation (pas de salon textuel ou pas la permission)' });
        } else if (result.error === 'CREATE_FAILED') {
          return reply(c, 500, { error: "Erreur lors de la création de l'invitation" });
        } else if (result.url) {
          // L'invitation est créée sur un autre shard : on la trace depuis ici, la base est partagée.
          if (result.code) {
            await tagInviteSource({
              guildId,
              code: result.code,
              sourceLabel: INVITE_SOURCE.supportAdmin(),
              inviterId: client.user?.id ?? null,
              inviterTag: client.user?.tag ?? null,
              maxUses: 1,
              expiresAt: new Date(Date.now() + 86400 * 1000),
            });
          }
          await auditInvite();
          return reply(c, 200, { url: result.url });
        }
      } else {
        const guild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        if (!guild) {
          return reply(c, 404, { error: 'Serveur introuvable' });

        }
        const channel = guild.channels.cache.find(c => c.type === 0 && c.permissionsFor(guild.members.me!)?.has('CreateInstantInvite'));
        if (!channel) {
          return reply(c, 400, { error: 'Impossible de créer une invitation (pas de salon textuel ou pas la permission)' });

        }
        try {
          const invite = await (channel as TextChannel).createInvite({ maxAge: 86400, maxUses: 1 });
          await recordBotInvite(invite, INVITE_SOURCE.supportAdmin());
          await auditInvite();
          return reply(c, 200, { url: invite.url });
        } catch (err) {
          return fail(c, err, "Erreur lors de la création de l'invitation");
        }
      }

    }

    // POST /api/admin/guilds/:guildId/leave
    if (parts[4] === 'leave' && method === 'POST') {
      if (client.shard) {
        const results = await client.shard.broadcastEval<{ success: boolean } | null, { guildId: string }>(async (shardClient, context) => {
          const guild = shardClient.guilds.cache.get(context.guildId);
          if (!guild) return null;
          try {
            Object.assign(guild, { leftByKotbo: true });
            await guild.leave();
            return { success: true };
          } catch {
            return { success: false };
          }
        }, { context: { guildId } });

        const result = results.find(r => r !== null);
        if (!result) {
          return reply(c, 404, { error: 'Serveur introuvable' });
        } else if (result.success) {
          await audit({
            action: 'guild.leave',
            targetType: 'guild',
            targetId: guildId,
            summary: `Bot retiré du serveur ${await getGuildName(client, guildId)}`,
          });
          return reply(c, 200, { success: true });
        } else {
          await audit({
            action: 'guild.leave',
            targetType: 'guild',
            targetId: guildId,
            summary: 'Départ du serveur impossible',
            outcome: 'FAILED',
          });
          return reply(c, 500, { error: 'Impossible de quitter le serveur' });
        }
      } else {
        const guild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
        if (!guild) {
          return reply(c, 404, { error: 'Serveur introuvable' });

        }
        try {
          const guildName = guild.name;
          Object.assign(guild, { leftByKotbo: true });
          await guild.leave();
          await audit({
            action: 'guild.leave',
            targetType: 'guild',
            targetId: guildId,
            summary: `Bot retiré du serveur ${guildName}`,
          });
          return reply(c, 200, { success: true });
        } catch (err) {
          return fail(c, err, 'Impossible de quitter le serveur');
        }
      }

    }
  }

  // Global Blacklist CRUD
  if (parts[2] === 'blacklist') {

    // POST /api/admin/blacklist
    if (method === 'POST') {
      try {
         const body = await readBody<{userId: string, reason?: string}>(c);
         if (!body || !body.userId) {
           return reply(c, 400, { error: 'ID Discord requis' });

         }
         const discordUser = await client.users.fetch(body.userId).catch(() => null);
         if (!discordUser) {
           return reply(c, 400, { error: 'Utilisateur Discord introuvable' });
         }
            await prisma.globalBlacklist.upsert({
              where: { userId: body.userId },
              update: { reason: body.reason },
              create: { userId: body.userId, reason: body.reason, addedBy: user.userId }
            });

            const blacklistSet: Set<string> = globalThis.KOTBO_BLACKLIST || new Set();
            blacklistSet.add(body.userId);
            globalThis.KOTBO_BLACKLIST = blacklistSet;

            await audit({
              action: 'blacklist.add',
              targetType: 'user',
              targetId: body.userId,
              summary: `${discordUser.username} ajouté à la blacklist globale`,
              metadata: body.reason ? { reason: body.reason } : undefined,
            });
            return reply(c, 201, { success: true });
      } catch (err) {
        logger.error('AdminAPI', 'Error adding to blacklist:', err);
        return fail(c, err, 'Erreur lors du traitement');
      }

    }

    // DELETE /api/admin/blacklist/:userId
    if (method === 'DELETE' && parts.length === 4) {
       const targetId = parts[3];
       try {
         await prisma.globalBlacklist.delete({ where: { userId: targetId } }).catch(() => {});

         const blacklistSet: Set<string> = globalThis.KOTBO_BLACKLIST;
         if (blacklistSet) {
           blacklistSet.delete(targetId);
         }

         await audit({
           action: 'blacklist.remove',
           targetType: 'user',
           targetId,
           summary: 'Utilisateur retiré de la blacklist globale',
         });
         return reply(c, 200, { success: true });
       } catch (err) {
         return fail(c, err, 'Erreur de base de données');
       }

    }
  }

  // GET/PUT /api/admin/bot-status - statuts du bot principal, appliqués en 15 s au plus
  if (parts[2] === 'bot-status' && parts.length === 3 && (method === 'GET' || method === 'PUT')) {
    try {
      if (method === 'GET') return reply(c, 200, await loadBotStatus());
      const settings = parseBotStatus(await readBody<unknown>(c));
      if (!settings) return reply(c, 400, { error: 'Réglage de statut invalide.' });
      await saveBotStatus(settings);
      await audit({ action: 'bot_status.update', summary: `Statuts du bot modifiés (${settings.entries.length})` });
      return reply(c, 200, settings);
    } catch (err) {
      return fail(c, err, 'Impossible de gérer les statuts du bot. Réessaie.', 'AdminAPI');
    }
  }

  // Global Config (Maintenance toggle)
  if (parts[2] === 'config') {

    // POST /api/admin/config
    if (method === 'POST') {
       try {
         const body = await readBody<{maintenance: boolean}>(c);
         if (!body || typeof body.maintenance !== 'boolean') {
           return reply(c, 400, { error: 'Valeur maintenance (boolean) requise' }); 

         }
         await prisma.botGlobalConfig.upsert({
           where: { key: 'MAINTENANCE_MODE' },
           update: { value: body.maintenance ? 'true' : 'false' },
           create: { key: 'MAINTENANCE_MODE', value: body.maintenance ? 'true' : 'false' }
         });
         globalThis.KOTBO_MAINTENANCE_MODE = body.maintenance;
         await audit({
           action: body.maintenance ? 'maintenance.enable' : 'maintenance.disable',
           summary: body.maintenance ? 'Maintenance globale activée' : 'Maintenance globale désactivée',
         });
         return reply(c, 200, { success: true });
       } catch (err) {
         return fail(c, err, 'Erreur de base de données');
       }

    }
  }

  // Journal des erreurs du bot (voir `botErrorLogService`)
  //   GET    /api/admin/errors?view=groups            groupes d'erreurs identiques
  //   GET    /api/admin/errors?group=:id&cursor=&limit occurrences d'un groupe (de tout le journal sans `group`)
  //   DELETE /api/admin/errors?group=:id              purge un groupe (tout le journal sans `group`)
  // POST | DELETE /api/admin/errors/resolve?group=:id  marque un groupe corrigé, ou le rouvre
  if (parts[2] === 'errors' && parts[3] === 'resolve' && parts.length === 4 && (method === 'POST' || method === 'DELETE')) {
    try {
      const groupId = url.searchParams.get('group');
      const group = groupId ? await resolveErrorGroup(groupId) : null;
      if (!group) return reply(c, 404, { error: "Ce groupe d'erreurs n'existe plus." });
      if (method === 'POST') await markErrorResolved(group, BOT_VERSION, user.userId);
      else await reopenError(group);
      await audit({
        action: method === 'POST' ? 'errors.resolve' : 'errors.reopen',
        summary: method === 'POST' ? `Erreur marquée corrigée en ${BOT_VERSION} : ${group.message}` : `Erreur rouverte : ${group.message}`,
      });
      return reply(c, 200, { success: true });
    } catch (err) {
      return fail(c, err, 'Erreur de base de données');
    }

  }

  // GET /api/admin/errors?view=stats  par jour, par source, nouvelles depuis le démarrage
  if (parts[2] === 'errors' && parts.length === 3 && method === 'GET' && url.searchParams.get('view') === 'stats') {
    try {
      return reply(c, 200, await getErrorStats());
    } catch (err) {
      return fail(c, err, 'Erreur de base de données');
    }

  }

  // ============================================================================
  // BROADCAST SYSTEM
  // ============================================================================

  if (parts[2] === 'broadcast') {

    // GET /api/admin/broadcast/:id/poll - Resultats du sondage, serveurs confondus
    if (method === 'GET' && parts.length === 5 && parts[4] === 'poll') {
      try {
        const results = await getPollResults(parts[3]);
        if (!results) {
          return reply(c, 404, { error: "Cette annonce n'a pas de sondage." });

        }
        const names = await prisma.broadcastDelivery.findMany({
          where: { broadcastId: parts[3], guildId: { in: results.byGuild.map((row) => row.guildId) } },
          select: { guildId: true, guildName: true },
        });
        const nameById = new Map(names.map((row) => [row.guildId, row.guildName]));
        return reply(c, 200, {
          ...results,
          byGuild: results.byGuild.map((row) => ({
            ...row,
            guildName: nameById.get(row.guildId) ?? client.guilds.cache.get(row.guildId)?.name ?? row.guildId,
          })),
        });
      } catch (err) {
        logger.error('AdminAPI', 'GET broadcast poll error:', err);
        return fail(c, err, 'Erreur lors du chargement des résultats', 'AdminAPI');
      }

    }

    // GET /api/admin/broadcast/:id/feedback - Retours reçus via la demande d'avis
    if (method === 'GET' && parts.length === 5 && parts[4] === 'feedback') {
      try {
        const rows = await prisma.broadcastFeedback.findMany({
          where: { broadcastId: parts[3] },
          orderBy: { createdAt: 'desc' },
          take: 200,
        });
        const names = await prisma.broadcastDelivery.findMany({
          where: { broadcastId: parts[3], guildId: { in: [...new Set(rows.map((row) => row.guildId))] } },
          select: { guildId: true, guildName: true },
        });
        const nameById = new Map(names.map((row) => [row.guildId, row.guildName]));
        return reply(c, 200, {
          feedbacks: rows.map((row) => ({
            id: row.id,
            userId: row.userId,
            guildId: row.guildId,
            guildName: nameById.get(row.guildId) ?? client.guilds.cache.get(row.guildId)?.name ?? row.guildId,
            content: row.content,
            createdAt: row.createdAt.toISOString(),
          })),
        });
      } catch (err) {
        logger.error('AdminAPI', 'GET broadcast feedback error:', err);
        return fail(c, err, 'Erreur lors du chargement des retours', 'AdminAPI');
      }

    }

    // GET /api/admin/broadcast/channels - Per-guild broadcast channel configuration
    if (method === 'GET' && parts[3] === 'channels' && parts.length === 4) {
      try {
        interface ShardGuildChannels {
          id: string;
          name: string;
          icon: string | null;
          memberCount: number;
          channels: { id: string; name: string; type: number; category: string | null; position: number }[];
        }

        let shardGuildChannels: ShardGuildChannels[];
        if (client.shard) {
          const results = await client.shard.broadcastEval<ShardGuildChannels[]>((shardClient) =>
            shardClient.guilds.cache.map((guild) => ({
              id: guild.id,
              name: guild.name,
              icon: guild.iconURL(),
              memberCount: guild.memberCount,
              channels: guild.channels.cache
                .filter((ch): ch is import('discord.js').TextChannel | import('discord.js').NewsChannel =>
                  (ch.type === 0 || ch.type === 5) && !!ch.permissionsFor(shardClient.user!)?.has(['ViewChannel', 'SendMessages']))
                .map((ch) => ({ id: ch.id, name: ch.name, type: ch.type, category: ch.parent?.name ?? null, position: ch.rawPosition }))
                .sort((a, b) => a.position - b.position),
            }))
          );
          shardGuildChannels = results.flat();
        } else {
          shardGuildChannels = client.guilds.cache.map((guild) => ({
            id: guild.id,
            name: guild.name,
            icon: guild.iconURL(),
            memberCount: guild.memberCount,
            channels: guild.channels.cache
              .filter((ch): ch is import('discord.js').TextChannel | import('discord.js').NewsChannel =>
                (ch.type === 0 || ch.type === 5) && !!ch.permissionsFor(client.user!)?.has(['ViewChannel', 'SendMessages']))
              .map((ch) => ({ id: ch.id, name: ch.name, type: ch.type, category: ch.parent?.name ?? null, position: ch.rawPosition }))
              .sort((a, b) => a.position - b.position),
          }));
        }

        const [dbGuilds, { fr: sourceChannel, en: sourceChannelEn }] = await Promise.all([
          prisma.guild.findMany({
            select: { id: true, broadcastChannelId: true },
          }),
          getBroadcastSources(),
        ]);
        const dbMap = new Map(dbGuilds.map((g) => [g.id, g] as const));

        const guilds = shardGuildChannels.map((g) => {
          const dbG = dbMap.get(g.id);
          const configuredId = dbG?.broadcastChannelId ?? null;
          const configured = configuredId ? g.channels.find((ch) => ch.id === configuredId) ?? null : null;
          return {
            id: g.id,
            name: g.name,
            icon: g.icon,
            memberCount: g.memberCount,
            broadcastChannelId: configuredId,
            broadcastChannelName: configured?.name ?? null,
            channelStatus: (!configuredId ? 'UNSET' : configured ? 'OK' : 'MISSING') as 'UNSET' | 'OK' | 'MISSING',
            channels: g.channels,
          };
        }).sort((a, b) => a.name.localeCompare(b.name));

        return reply(c, 200, { guilds, sourceChannel, sourceChannelEn });
      } catch (err) {
        logger.error('AdminAPI', 'GET broadcast channels error:', err);
        return fail(c, err, 'Erreur lors de la récupération des salons', 'AdminAPI');
      }

    }

    // PUT /api/admin/broadcast/source - Configure le salon d'annonces source (non code en dur)
    if (method === 'PUT' && parts[3] === 'source' && parts.length === 4) {
      try {
        const body = await readBody<{ guildId?: string | null; channelId?: string | null; lang?: 'fr' | 'en' }>(c);
        const lang = body?.lang === 'en' ? 'en' : 'fr';
        const guildId = body?.guildId?.trim() || null;
        const channelId = body?.channelId?.trim() || null;

        if (!guildId && !channelId) {
          await setBroadcastSourceConfig(null, lang);
          await audit({
            action: 'broadcast.source.clear',
            targetType: 'broadcast_source',
            summary: `Salon d'annonces source ${lang.toUpperCase()} retiré`,
          });
          return reply(c, 200, { ok: true, sourceChannel: null });
        }

        if (!guildId || !channelId) {
          return reply(c, 400, { error: 'Serveur et salon requis.' });
        }

        const check = await validateBroadcastSourceChannel(client, guildId, channelId);
        if (!check.ok) {
          return reply(c, 400, { error: check.error });
        }

        const config = { guildId, channelId };
        await setBroadcastSourceConfig(config, lang);
        const subscribeSummary = await subscribeAllGuildsToBroadcastSource(client, { maxImmediate: 25 });
        await audit({
          action: 'broadcast.source.update',
          targetType: 'broadcast_source',
          targetId: channelId,
          summary: `Salon d'annonces source ${lang.toUpperCase()} défini : #${check.channelName} (${check.guildName}) — ${subscribeSummary.subscribed} abonné(s), ${subscribeSummary.alreadySubscribed} déjà abonné(s)`,
          metadata: {
            ...config,
            subscribed: subscribeSummary.subscribed,
            alreadySubscribed: subscribeSummary.alreadySubscribed,
            skipped: subscribeSummary.skipped,
            failed: subscribeSummary.failed,
            pending: subscribeSummary.pending ?? 0,
          },
        });

        return reply(c, 200, {
          ok: true,
          sourceChannel: config,
          guildName: check.guildName,
          channelName: check.channelName,
          subscribeSummary,
        });
      } catch (err) {
        logger.error('AdminAPI', 'PUT broadcast source error:', err);
        return fail(c, err, "Erreur lors de la configuration du salon d'annonces source", 'AdminAPI');
      }
    }

    // POST /api/admin/broadcast/source/subscribe-all - Abonne tous les serveurs au salon d'annonces source
    if (method === 'POST' && parts[3] === 'source' && parts[4] === 'subscribe-all' && parts.length === 5) {
      try {
        const source = await getBroadcastSourceConfig();
        if (!source) {
          return reply(c, 400, { error: "Aucun salon d'annonces source n'est configuré." });
        }

        const summary = await subscribeAllGuildsToBroadcastSource(client);
        await audit({
          action: 'broadcast.source.subscribe_all',
          targetType: 'broadcast_source',
          targetId: source.channelId,
          summary: `Abonnement global : ${summary.subscribed} abonné(s), ${summary.alreadySubscribed} déjà abonné(s), ${summary.skipped} ignoré(s), ${summary.failed} échec(s)`,
          metadata: {
            total: summary.total,
            subscribed: summary.subscribed,
            alreadySubscribed: summary.alreadySubscribed,
            skipped: summary.skipped,
            failed: summary.failed,
          },
        });

        return reply(c, 200, summary);
      } catch (err) {
        logger.error('AdminAPI', 'POST broadcast subscribe-all error:', err);
        return fail(c, err, "Erreur lors de l'abonnement des serveurs", 'AdminAPI');
      }
    }

    // POST /api/admin/broadcast/channels/:guildId/subscribe - Abonne un serveur au salon source
    if (method === 'POST' && parts[3] === 'channels' && parts[5] === 'subscribe' && parts.length === 6) {
      const guildId = parts[4];
      try {
        const source = await getBroadcastSourceForGuild(client, guildId);
        if (!source) {
          return reply(c, 400, { error: "Aucun salon d'annonces source n'est configuré pour ce serveur." });
        }

        const result = await subscribeGuildToBroadcastSource(client, guildId, source.channelId);
        return reply(c, result.status === 'FAILED' ? 400 : 200, result);
      } catch (err) {
        logger.error('AdminAPI', 'POST broadcast channel subscribe error:', err);
        return fail(c, err, "Erreur lors de l'abonnement du serveur", 'AdminAPI');
      }
    }

    // PUT /api/admin/broadcast/channels/:guildId - Set the broadcast channel for a guild
    if (method === 'PUT' && parts[3] === 'channels' && parts.length === 5) {
      const guildId = parts[4];
      try {
        const body = await readBody<{ channelId?: string | null }>(c);
        const channelId = body?.channelId?.trim() || null;

        if (channelId) {
          let check: { ok: boolean; reason?: string } | null = null;
          if (client.shard) {
            const results = await client.shard.broadcastEval<{ ok: boolean; reason?: string } | null, { guildId: string; channelId: string }>((shardClient, ctx) => {
              const guild = shardClient.guilds.cache.get(ctx.guildId);
              if (!guild) return null;
              const ch = guild.channels.cache.get(ctx.channelId);
              if (!ch || (ch.type !== 0 && ch.type !== 5)) return { ok: false, reason: 'NOT_FOUND' };
              const canSend = !!ch.permissionsFor(shardClient.user!)?.has(['ViewChannel', 'SendMessages']);
              return canSend ? { ok: true } : { ok: false, reason: 'NO_PERMS' };
            }, { context: { guildId, channelId } });
            check = results.find((r) => r !== null) ?? null;
          } else {
            const guild = client.guilds.cache.get(guildId);
            if (guild) {
              const ch = guild.channels.cache.get(channelId);
              if (!ch || (ch.type !== 0 && ch.type !== 5)) check = { ok: false, reason: 'NOT_FOUND' };
              else check = ch.permissionsFor(client.user!)?.has(['ViewChannel', 'SendMessages']) ? { ok: true } : { ok: false, reason: 'NO_PERMS' };
            }
          }

          if (!check) {
            return reply(c, 404, { error: 'Serveur introuvable' });

          }
          if (!check.ok) {
            return reply(c, 400, { error: check.reason === 'NO_PERMS' ? "Le bot ne peut pas écrire dans ce salon" : 'Salon introuvable sur ce serveur' });

          }
        }

        await prisma.guild.upsert({
          where: { id: guildId },
          update: { broadcastChannelId: channelId },
          create: { id: guildId, broadcastChannelId: channelId },
        });
        invalidateGuildSubscriptionCache(guildId);

        let subscription = null;
        if (channelId) {
          const source = await getBroadcastSourceForGuild(client, guildId);
          if (source) {
            subscription = await subscribeGuildToBroadcastSource(client, guildId, source.channelId, channelId);
          }
        }

        return reply(c, 200, { ok: true, guildId, channelId, subscription });
      } catch (err) {
        logger.error('AdminAPI', 'PUT broadcast channel error:', err);
        return fail(c, err, 'Erreur lors de la configuration du salon', 'AdminAPI');
      }

    }

    // GET /api/admin/broadcast - Broadcast history
    if (method === 'GET' && parts.length === 3) {
      try {
        const limit = Math.min(Number(url.searchParams.get('limit')) || 20, 100);
        const logs = await prisma.broadcastLog.findMany({
          orderBy: { createdAt: 'desc' },
          take: limit,
        });
        const enriched = await Promise.all(logs.map(async (log) => {
          try {
            const discordUser = await client.users.fetch(log.sentBy);
            return { ...log, username: discordUser.username, avatarUrl: discordUser.displayAvatarURL() };
          } catch {
            return { ...log, username: 'Inconnu', avatarUrl: null };
          }
        }));
        return reply(c, 200, { logs: enriched });
      } catch (err) {
        logger.error('AdminAPI', 'GET broadcast history error:', err);
        return fail(c, err, "Erreur lors de la récupération de l'historique", 'AdminAPI');
      }

    }

    // POST /api/admin/broadcast - Envoi immediat, programmation ou simulation
    if (method === 'POST' && parts.length === 3) {
      try {
        const body = await readBody<BroadcastRequestBody>(c);
        if (!body) {
          return reply(c, 400, { error: 'Corps de requête requis' });

        }

        let normalized;
        try {
          normalized = normalizeBroadcastContent(body);
        } catch (err) {
          if (err instanceof BroadcastValidationError) {
            return reply(c, 400, { error: err.message, field: err.field });

          }
          throw err;
        }

        // Une seule voie d'envoi : le salon source, que Discord diffuse aux salons abonnes.
        // Plus d'envoi serveur par serveur, c'est lui qui declenchait les 429.
        const { fr: sourceConfig, en: sourceEn } = await getBroadcastSources();
        if (!sourceConfig) {
          return reply(c, 400, { error: NO_BROADCAST_SOURCE_MESSAGE });
        }
        if (!normalized.translations?.en) {
          return reply(c, 400, { error: 'La version anglaise de l’annonce est obligatoire.', field: 'translations' });
        }
        const conflict = sourceModeConflict(normalized);
        if (conflict) {
          return reply(c, 400, { error: conflict });
        }
        const totalTargeted = Math.max(1, await countBroadcastGuilds(client));

        // Simulation : on renvoie la cible et les avertissements sans rien envoyer.
        if (body.dryRun === true) {
          return reply(c, 200, {
            dryRun: true,
            viaSourceChannel: true,
            sourceChannel: sourceConfig,
            totalTargeted,
            target: normalized.target,
            channelPref: normalized.channelPref,
            warnings: normalized.warnings,
            unconfiguredCount: 0,
          });
        }

        // Programmation : on persiste sans envoyer, le planificateur reprend la main.
        const scheduledAt = body.scheduledAt ? new Date(body.scheduledAt) : null;
        if (scheduledAt && Number.isNaN(scheduledAt.getTime())) {
          return reply(c, 400, { error: 'Date de programmation invalide.', field: 'scheduledAt' });

        }
        if (scheduledAt && scheduledAt.getTime() < Date.now() - 60_000) {
          return reply(c, 400, { error: 'La date de programmation est dans le passé.', field: 'scheduledAt' });

        }

        const record = await prisma.broadcastLog.create({
          data: {
            sentBy: user.userId,
            title: normalized.title,
            message: body.message.trim(),
            color: normalized.color,
            thumbnailUrl: normalized.thumbnailUrl,
            imageUrl: normalized.imageUrl,
            footerText: normalized.footerText,
            target: normalized.target,
            targetGuilds: normalized.targetGuilds,
            channelPref: normalized.channelPref,
            pollOptions: normalized.pollOptions,
            pollClosesAt: normalized.pollClosesAt,
            feedbackLabel: normalized.feedbackLabel,
            translations: normalized.translations ?? undefined,
            totalTargeted,
            status: scheduledAt ? 'SCHEDULED' : 'SENDING',
            scheduledAt,
            startedAt: scheduledAt ? null : new Date(),
          },
        });

        if (scheduledAt) {
          await audit({
            action: 'broadcast.schedule',
            targetType: 'broadcast',
            targetId: record.id,
            summary: `Annonce programmée pour ${scheduledAt.toISOString()} vers ${totalTargeted} serveur(s)`,
            metadata: { target: normalized.target, channelPref: normalized.channelPref },
          });
          return reply(c, 200, {
            success: true,
            scheduled: true,
            broadcastId: record.id,
            scheduledAt: scheduledAt.toISOString(),
            totalTargeted,
            warnings: normalized.warnings,
          });

        }

        const deliveries = await deliverBroadcastViaSource(client, sourceConfig, {
          broadcastId: record.id,
          title: normalized.title,
          message: normalized.message,
          color: normalized.color,
          thumbnailUrl: normalized.thumbnailUrl,
          imageUrl: normalized.imageUrl,
          footerText: normalized.footerText,
          hasPoll: normalized.pollOptions.length > 0,
          feedbackLabel: normalized.feedbackLabel,
          translations: normalized.translations,
        }, sourceEn);

        const finalTotal = deliveries.length;
        const { successCount, failCount } = await finalizeBroadcast(record.id, deliveries, finalTotal);
        await markBroadcastMediaUsed([normalized.imageUrl, normalized.thumbnailUrl, normalized.translations?.en?.imageUrl]);

        if (successCount > 0) {
          void notifyBroadcastToDashboardUsers({
            id: record.id,
            title: normalized.title,
            message: normalized.message,
            pollOptions: normalized.pollOptions,
            feedbackLabel: normalized.feedbackLabel,
          }).catch((err) => logger.warn('AdminAPI', `Notifications dashboard en échec pour ${record.id}: ${(err as Error).message}`));
        }

        await audit({
          action: 'broadcast.send',
          targetType: 'broadcast',
          targetId: record.id,
          summary: `Annonce envoyée : ${successCount} succès, ${failCount} échec(s) sur ${finalTotal} serveur(s)`,
          metadata: { target: normalized.target, channelPref: normalized.channelPref, hasImage: Boolean(normalized.imageUrl) },
          outcome: successCount > 0 ? 'OK' : 'FAILED',
        });

        return reply(c, 200, {
          success: true,
          broadcastId: record.id,
          successCount,
          failCount,
          totalTargeted: finalTotal,
          warnings: normalized.warnings,
          // Detail borne : la page en affiche l'essentiel, le reste vient de
          // `/api/admin/broadcast/:id/deliveries` a la demande.
          failures: deliveries.filter((d) => d.status !== 'SENT').slice(0, 50),
        });
      } catch (err: unknown) {
        const errMessage = err instanceof Error ? err.message : String(err);
        logger.error('AdminAPI', `Broadcast error: ${errMessage}`);
        return reply(c, 500, { error: "Erreur lors de l'envoi du broadcast" });
      }

    }
  }

  // --- GLOBAL ADMIN CODES AND DEACTIVATION ---
  const isGlobalAdmin = await resolveAdminAccess(client, user.userId);
  if (!isGlobalAdmin) {
    return reply(c, 403, { error: 'Accès réservé aux administrateurs globaux Kotbo.' });

  }

  // ═══════════════════════════════════════════════════════════════════════════
  // Facturation - reprise en main d'un serveur
  //
  // Ces routes existent parce que Stripe ne couvre pas tout : un partenariat,
  // un geste commercial après une panne, un abonnement créé à la main dans
  // l'interface Stripe, un essai gâché. Chacune de ces situations se règle ici
  // plutôt que par un UPDATE en base, ce qui laisse une trace dans le journal
  // d'audit et purge les caches qu'un UPDATE aurait laissés périmés.
  // ═══════════════════════════════════════════════════════════════════════════

  // GET /api/admin/billing : état commercial de tous les serveurs connus
  if (parts.length === 3 && parts[2] === 'billing' && method === 'GET') {
    try {
      const shardGuilds = await collectShardGuilds(client);
      const shardGuildNames = new Map(shardGuilds.map((g: { id: string; name: string }) => [g.id, g.name] as const));
      const liveGuildIds = new Set(shardGuilds.map((g: { id: string }) => g.id));

      const [rows, trials] = await Promise.all([
        prisma.guild.findMany({
          select: {
            id: true,
            plan: true,
            accessType: true,
            accessExpiresAt: true,
            stripeCustomerId: true,
            stripeSubscriptionId: true,
            stripeSubscriptionStatus: true,
            stripeCurrentPeriodEnd: true,
            stripeCancelAtPeriodEnd: true,
          },
        }),
        prisma.billingTrial.findMany({
          select: { guildId: true, discordUserId: true, subscriptionId: true, reservedAt: true, startedAt: true },
        }),
      ]);

      const trialByGuild = new Map(trials.map((t) => [t.guildId, t] as const));
      const absentGuildIds = rows.map((r) => r.id).filter((id) => !liveGuildIds.has(id));
      const knownNames = absentGuildIds.length > 0 ? await getKnownGuildNames(client, absentGuildIds) : new Map<string, string>();

      const guilds = rows.map((row) => {
        const trial = trialByGuild.get(row.id) ?? null;
        return {
          id: row.id,
          // Un serveur peut être en base sans que le bot y soit encore (il l'a
          // quitté, ou il est sur une autre instance) : on ne le cache pas, son
          // abonnement continue d'exister.
          name: shardGuildNames.get(row.id) ?? knownNames.get(row.id) ?? null,
          present: liveGuildIds.has(row.id),
          plan: normalizePlanKey(row.plan),
          accessType: row.accessType,
          accessExpiresAt: row.accessExpiresAt,
          stripeCustomerId: row.stripeCustomerId,
          stripeSubscriptionId: row.stripeSubscriptionId,
          stripeSubscriptionStatus: row.stripeSubscriptionStatus,
          stripeCurrentPeriodEnd: row.stripeCurrentPeriodEnd,
          stripeCancelAtPeriodEnd: row.stripeCancelAtPeriodEnd,
          trial: trial
            ? {
                discordUserId: trial.discordUserId,
                // Sans abonnement rattaché, la ligne n'est qu'une réservation :
                // quelqu'un a ouvert la page de paiement sans aller au bout.
                consumed: Boolean(trial.subscriptionId),
                reservedAt: trial.reservedAt,
                startedAt: trial.startedAt,
              }
            : null,
        };
      });

      const counts: Record<string, number> = {};
      for (const key of PLAN_KEYS) counts[key] = 0;
      for (const guild of guilds) counts[guild.plan] = (counts[guild.plan] ?? 0) + 1;

      return reply(c, 200, {
        enabled: isBillingEnabled(),
        // Pro et Ultimate ne s'attribuent plus ; restent listés tant qu'un serveur les a.
        plans: PLAN_REGISTRY.filter((d) => d.listed || d.key === 'CUSTOM' || (counts[d.key] ?? 0) > 0).map((definition) => ({ key: definition.key, name: definition.name })),
        counts,
        trialDays: TRIAL_DAYS,
        subscriptions: guilds.filter((g) => g.stripeSubscriptionId).length,
        trials: trials.filter((t) => t.subscriptionId).length,
        guilds,
      });
    } catch (err) {
      logger.error('AdminAPI', "Erreur lors de la lecture de l'état de facturation :", err);
      return fail(c, err, "Erreur lors de la lecture de l'état de facturation.", 'AdminAPI');
    }

  }

  // POST /api/admin/guilds/:guildId/billing/transfer : déplace l'abonnement vers un autre serveur
  if (parts.length === 6 && parts[2] === 'guilds' && parts[4] === 'billing' && parts[5] === 'transfer' && method === 'POST') {
    const guildId = parts[3];
    try {
      const body = await readBody<{ targetGuildId?: string }>(c);
      const targetGuildId = typeof body?.targetGuildId === 'string' ? body.targetGuildId.trim() : '';
      if (!/^\d{15,25}$/.test(targetGuildId)) {
        return reply(c, 400, { error: 'Identifiant du serveur de destination invalide.' });

      }

      // Pas de contrôle d'appartenance ici : c'est le rôle du transfert manuel.
      // Le propriétaire de facturation reste celui d'origine (l'admin ne le devient pas).
      const { transferSubscription, TransferError } = await import('../../services/billing/subscriptionSync.js');
      try {
        await transferSubscription(guildId, targetGuildId, null);
      } catch (err) {
        if (err instanceof TransferError) {
          return reply(c, err.status, { error: err.message });

        }
        throw err;
      }
      await Promise.all([invalidatePlan(guildId), invalidatePlan(targetGuildId)]);

      await audit({
        action: 'guild.billing.transfer',
        targetType: 'guild',
        targetId: guildId,
        summary: `Abonnement de ${await getGuildName(client, guildId)} transféré vers ${await getGuildName(client, targetGuildId)}`,
        metadata: { targetGuildId, manual: true },
      });

      return reply(c, 200, { ok: true, message: 'Abonnement transféré.' });
    } catch (err) {
      logger.error('AdminAPI', "Erreur lors du transfert d'abonnement :", err);
      return fail(c, err, "Erreur lors du transfert d'abonnement.", 'AdminAPI');
    }

  }

  // POST /api/admin/guilds/:guildId/billing/resync : relit l'abonnement Stripe
  if (parts.length === 6 && parts[2] === 'guilds' && parts[4] === 'billing' && parts[5] === 'resync' && method === 'POST') {
    const guildId = parts[3];
    try {
      const guild = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { stripeSubscriptionId: true },
      });

      if (!guild?.stripeSubscriptionId) {
        return reply(c, 404, { error: "Ce serveur n'a pas d'abonnement Stripe rattaché." });

      }

      // Rattrapage d'un webhook perdu : `syncSubscription` recalcule l'état
      // complet à partir de l'abonnement, exactement comme le ferait
      // l'événement manquant. Idempotent, donc sans risque à relancer.
      const { retrieveSubscription } = await import('../../services/billing/stripeService.js');
      const { syncSubscription } = await import('../../services/billing/subscriptionSync.js');

      const subscription = await retrieveSubscription(guild.stripeSubscriptionId);
      if (!subscription) {
        return reply(c, 404, { error: "Cet abonnement n'existe plus côté Stripe (ou la clé est celle d'un autre compte)." });

      }

      await syncSubscription(subscription);

      await audit({
        action: 'guild.billing.resync',
        targetType: 'guild',
        targetId: guildId,
        summary: `Abonnement Stripe resynchronisé pour ${await getGuildName(client, guildId)}`,
        metadata: { subscriptionId: guild.stripeSubscriptionId, status: subscription.status },
      });

      return reply(c, 200, { ok: true, status: subscription.status, message: `Abonnement relu : statut ${subscription.status}.` });
    } catch (err) {
      logger.error('AdminAPI', 'Erreur lors de la resynchronisation Stripe :', err);
      return fail(c, err, 'Erreur lors de la resynchronisation Stripe.', 'AdminAPI');
    }

  }

  // DELETE /api/admin/activation-codes/:id
  if (parts.length === 4 && parts[2] === 'activation-codes' && method === 'DELETE') {
    const codeId = parts[3];
    try {
      const codeRow = await prisma.activationCode.findUnique({
        where: { id: codeId }
      });

      if (!codeRow) {
        return reply(c, 404, { error: 'Code introuvable.' });

      }

      if (codeRow.usedByGuildId) {
        // Le serveur perd son accès sur décision humaine : il faut le lui dire.
        // Jamais bloquant, une notification ratée ne doit pas annuler la révocation.
        if (await revokeCodeAccess(codeRow.usedByGuildId)) {
          await announceAccessRevoked(client, codeRow.usedByGuildId).catch((err) =>
            logger.warn('AdminAPI', `Impossible de prévenir ${codeRow.usedByGuildId} de la révocation :`, err),
          );
        }
      }

      await prisma.activationCode.delete({
        where: { id: codeId }
      });
      await audit({
        action: 'activation_code.revoke',
        targetType: 'activation_code',
        targetId: codeId,
        summary: codeRow.usedByGuildId
          ? `Code d'activation révoqué pour le serveur ${codeRow.usedByGuildId}`
          : "Code d'activation inutilisé révoqué",
        metadata: { guildId: codeRow.usedByGuildId ?? null },
      });

      return reply(c, 200, { ok: true });
    } catch (err) {
      logger.error('AdminAPI', 'Erreur lors de la suppression du code :', err);
      return fail(c, err, "Erreur lors de la suppression du code d'activation.", 'AdminAPI');
    }

  }

  // POST /api/admin/guilds/:guildId/rescan-stats
  if (parts.length === 5 && parts[2] === 'guilds' && parts[4] === 'rescan-stats' && method === 'POST') {
    const guildId = parts[3];

    // Check if guild exists across shards
    let guildExists = false;
    if (client.shard) {
      const results = await client.shard.broadcastEval<boolean, string>((c, id) => c.guilds.cache.has(id), { context: guildId });
      guildExists = results.some(r => r);
    } else {
      guildExists = client.guilds.cache.has(guildId) || !!(await client.guilds.fetch(guildId).catch(() => null));
    }

    if (!guildExists) {
      return reply(c, 404, { error: 'Serveur introuvable' });

    }

    try {
      const body = await readBody<{ force?: boolean; forcer?: boolean }>(c);
      const force = !!(body?.force || body?.forcer);
      await audit({
        action: 'guild.rescan_stats',
        targetType: 'guild',
        targetId: guildId,
        summary: `Rescan de l'historique demandé${force ? ' (forcé)' : ''}`,
      });

      if (client.shard) {
        const results = await client.shard.broadcastEval<{ status: string; error?: string } | null, { guildId: string; force: boolean; servicePath: string }>(async (shardClient, context) => {
          const guild = shardClient.guilds.cache.get(context.guildId);
          if (!guild) return null;
          try {
            const { startHistoricalScraping } = await import(context.servicePath);
            const result = await startHistoricalScraping(shardClient, context.guildId, context.force);
            return { status: result.status };
          } catch (err) {
            return { status: 'FAILED', error: err instanceof Error ? err.message : String(err) };
          }
        }, { context: { guildId, force, servicePath } });

        const result = results.find(r => r !== null);
        if (!result) {
          return reply(c, 404, { error: 'Serveur introuvable' });
        } else if (result.status === 'STARTED') {
          return reply(c, 200, { ok: true, message: 'Scraping historique lancé avec succès.' });
        } else if (result.status === 'ALREADY_COMPLETED') {
          return reply(c, 200, { ok: true, message: "L'historique est déjà entièrement synchronisé." });
        } else if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else {
          return reply(c, 500, { error: result.error || 'Erreur lors du lancement du scraping' });
        }
      } else {
        const { startHistoricalScraping } = await import('../../services/analytics/messageScraperService.js');
        const result = await startHistoricalScraping(client, guildId, force);
        if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else {
          return reply(c, 200, {
            ok: true,
            message: result.status === 'ALREADY_COMPLETED'
              ? "L'historique est déjà entièrement synchronisé."
              : 'Scraping historique lancé avec succès.',
          });
        }
      }
    } catch (err) {
      logger.error('AdminAPI', 'POST rescan-stats error:', err);
      return fail(c, err, 'Erreur lors du lancement du scraping', 'AdminAPI');
    }

  }

  // POST /api/admin/guilds/:guildId/resync-all
  if (parts.length === 5 && parts[2] === 'guilds' && parts[4] === 'resync-all' && method === 'POST') {
    const guildId = parts[3];

    try {
      await audit({
        action: 'guild.resync_all',
        targetType: 'guild',
        targetId: guildId,
        summary: 'Synchronisation complète demandée',
      });
      if (client.shard) {
        const results = await client.shard.broadcastEval<
          { status: string; error?: string } | null,
          { guildId: string; servicePath: string }
        >(async (shardClient, context) => {
          if (!shardClient.guilds.cache.has(context.guildId)) return null;
          try {
            const { startGuildDataSync } = await import(context.servicePath);
            const result = await startGuildDataSync(shardClient, context.guildId);
            return { status: result.status };
          } catch (error) {
            return { status: 'FAILED', error: error instanceof Error ? error.message : String(error) };
          }
        }, { context: { guildId, servicePath: guildDataSyncServicePath } });

        const result = results.find((entry) => entry !== null);
        if (!result) {
          return reply(c, 404, { error: 'Serveur introuvable' });
        } else if (result.status === 'STARTED') {
          return reply(c, 202, { ok: true, status: result.status, message: 'Synchronisation complète lancée.' });
        } else if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else if (result.status === 'NOT_ACTIVATED') {
          return reply(c, 400, { error: "Le serveur doit être activé avant d'être synchronisé." });
        } else {
          return reply(c, 500, { error: result.error || 'Impossible de lancer la synchronisation complète.' });
        }
      } else {
        if (!client.guilds.cache.has(guildId) && !(await client.guilds.fetch(guildId).catch(() => null))) {
          return reply(c, 404, { error: 'Serveur introuvable' });

        }

        const { startGuildDataSync } = await import('../../services/analytics/guildDataSyncService.js');
        const result = await startGuildDataSync(client, guildId);
        if (result.status === 'STARTED') {
          return reply(c, 202, { ok: true, status: result.status, message: 'Synchronisation complète lancée.' });
        } else if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else if (result.status === 'NOT_ACTIVATED') {
          return reply(c, 400, { error: "Le serveur doit être activé avant d'être synchronisé." });
        } else {
          return reply(c, 404, { error: 'Serveur introuvable' });
        }
      }
    } catch (error) {
      logger.error('AdminAPI', 'POST resync-all error:', error);
      return fail(c, error, 'Erreur lors du lancement de la synchronisation complète.', 'AdminAPI');
    }

  }

  // POST /api/admin/guilds/:guildId/rescan-members
  if (parts.length === 5 && parts[2] === 'guilds' && parts[4] === 'rescan-members' && method === 'POST') {
    const guildId = parts[3];

    let guildExists = false;
    if (client.shard) {
      const results = await client.shard.broadcastEval<boolean, string>((c, id) => c.guilds.cache.has(id), { context: guildId });
      guildExists = results.some(r => r);
    } else {
      guildExists = client.guilds.cache.has(guildId) || !!(await client.guilds.fetch(guildId).catch(() => null));
    }

    if (!guildExists) {
      return reply(c, 404, { error: 'Serveur introuvable' });

    }

    try {
      const body = await readBody<{ force?: boolean }>(c);
      const force = !!body?.force;
      await audit({
        action: 'guild.rescan_members',
        targetType: 'guild',
        targetId: guildId,
        summary: `Rescan des membres demandé${force ? ' (forcé)' : ''}`,
      });

      const memberServicePath = path.resolve(__dirname, '../../services/analytics/memberScraperService.js');

      if (client.shard) {
        const results = await client.shard.broadcastEval<{ status: string; error?: string } | null, { guildId: string; force: boolean; servicePath: string }>(async (shardClient, context) => {
          const guild = shardClient.guilds.cache.get(context.guildId);
          if (!guild) return null;
          try {
            const { startMemberScraping } = await import(context.servicePath);
            const result = await startMemberScraping(shardClient, context.guildId, context.force);
            return { status: result.status };
          } catch (err) {
            return { status: 'FAILED', error: err instanceof Error ? err.message : String(err) };
          }
        }, { context: { guildId, force, servicePath: memberServicePath } });

        const result = results.find(r => r !== null);
        if (!result) {
          return reply(c, 404, { error: 'Serveur introuvable' });
        } else if (result.status === 'STARTED') {
          return reply(c, 200, { ok: true, message: 'Scraping des membres lancé avec succès.' });
        } else if (result.status === 'ALREADY_COMPLETED') {
          return reply(c, 200, { ok: true, message: 'Les membres sont déjà synchronisés.' });
        } else if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else {
          return reply(c, 500, { error: result.error || 'Erreur lors du lancement du scraping membres' });
        }
      } else {
        const { startMemberScraping } = await import('../../services/analytics/memberScraperService.js');
        const result = await startMemberScraping(client, guildId, force);
        if (result.status === 'ALREADY_RUNNING') {
          return reply(c, 409, { error: 'Une synchronisation est déjà en cours sur ce serveur.' });
        } else {
          return reply(c, 200, {
            ok: true,
            message: result.status === 'ALREADY_COMPLETED'
              ? 'Les membres sont déjà synchronisés.'
              : 'Scraping des membres lancé avec succès.',
          });
        }
      }
    } catch (err) {
      logger.error('AdminAPI', 'POST rescan-members error:', err);
      return fail(c, err, 'Erreur lors du lancement du scraping membres', 'AdminAPI');
    }

  }

  // ============================================================================
  // WHITE-LABEL INSTANCE MANAGEMENT
  // ============================================================================

  // POST /api/admin/whitelabel/:id/(start|stop) - Lance ou arrête une instance à chaud
  if (parts[2] === 'whitelabel' && parts[3] && (parts[4] === 'start' || parts[4] === 'stop') && parts.length === 5 && method === 'POST') {
    try {
      const instance = await prisma.whiteLabelInstance.findUnique({ where: { id: parts[3] } });
      if (!instance) {
        return reply(c, 404, { error: 'Instance introuvable' });

      }
      if (!client.shard) {
        return reply(c, 503, { error: 'Le bot ne tourne pas sous le gestionnaire de shards.' });

      }
      const start = parts[4] === 'start';
      await prisma.whiteLabelInstance.update({ where: { id: instance.id }, data: { enabled: start } });
      if (!start && instance.slug.startsWith('cb-')) {
        await prisma.customBotConfig.updateMany({ where: { guildId: instance.slug.slice(3) }, data: { isRunning: false } });
      }
      await client.shard.send({ type: start ? 'custom-instance-start' : 'custom-instance-stop', instanceId: instance.id });
      await audit({
        action: start ? 'whitelabel.start' : 'whitelabel.stop',
        targetType: 'whitelabel',
        targetId: instance.id,
        summary: `Instance ${instance.slug} ${start ? 'lancée' : 'arrêtée'} depuis la console`,
        metadata: { slug: instance.slug },
      });
      return reply(c, 200, { ok: true });
    } catch (err) {
      logger.error('AdminAPI', 'POST whitelabel start/stop error:', err);
      return fail(c, err, "Erreur lors du lancement ou de l'arrêt de l'instance", 'AdminAPI');
    }

  }

  // POST /api/admin/whitelabel/:id/guilds - Bind a guild to an instance
  if (parts[2] === 'whitelabel' && parts[3] && parts[4] === 'guilds' && parts.length === 5 && method === 'POST') {
    try {
      const body = await readBody(c);
      if (!body?.guildId) { return reply(c, 400, { error: 'guildId requis' });  }

      const instance = await prisma.whiteLabelInstance.findUnique({
        where: { id: parts[3] },
        include: { _count: { select: { guilds: true } } },
      });

      if (!instance) {
        return reply(c, 404, { error: 'Instance introuvable' });

      }

      if (instance._count.guilds >= instance.maxGuilds) {
        return reply(c, 409, { error: `Limite atteinte : ${instance.maxGuilds} guild(s) maximum pour cette instance.` });

      }

      const { count: bound } = await prisma.guild.updateMany({
        where: { id: String(body.guildId) },
        data: { instanceId: instance.id },
      });
      if (bound === 0) {
        return reply(c, 404, { error: 'Serveur introuvable' });
      }
      await audit({
        action: 'whitelabel.bind_guild',
        targetType: 'guild',
        targetId: String(body.guildId),
        summary: `Serveur rattaché à l'instance marque blanche ${instance.slug}`,
        metadata: { instanceId: instance.id },
      });
      await refreshGuildOwnership();

      return reply(c, 200, { ok: true });
    } catch (err) {
      logger.error('AdminAPI', 'POST whitelabel/:id/guilds error:', err);
      return fail(c, err, 'Erreur lors du rattachement de la guild', 'AdminAPI');
    }

  }

  // DELETE /api/admin/whitelabel/:id/guilds/:guildId - Unbind a guild
  if (parts[2] === 'whitelabel' && parts[3] && parts[4] === 'guilds' && parts[5] && parts.length === 6 && method === 'DELETE') {
    try {
      await prisma.guild.update({
        where: { id: parts[5] },
        data: { instanceId: null },
      });
      await audit({
        action: 'whitelabel.unbind_guild',
        targetType: 'guild',
        targetId: parts[5],
        summary: "Serveur détaché de son instance marque blanche",
        metadata: { instanceId: parts[3] },
      });
      await refreshGuildOwnership();

      return reply(c, 200, { ok: true });
    } catch (err) {
      logger.error('AdminAPI', 'DELETE whitelabel guild unbind error:', err);
      return fail(c, err, 'Erreur lors du détachement de la guild', 'AdminAPI');
    }

  }

  // ── RGPD : retrait des avis de satisfaction publiés sur Discord ──
  // DELETE /api/admin/gdpr/:userId/satisfaction-reviews
  // À appeler avant d'effacer les lignes en base : l'identifiant du message
  // publié n'existe que sur la ligne de l'avis.
  if (parts[2] === 'gdpr' && parts[3] && parts[4] === 'satisfaction-reviews' && parts.length === 5 && method === 'DELETE') {
    const userId = parts[3];

    if (!/^\d{5,25}$/.test(userId)) {
      return reply(c, 400, { error: 'Identifiant Discord invalide.' });

    }

    try {
      const { deleteSatisfactionReviewMessages } = await import('../../services/features/ticketSatisfactionService.js');
      const result = await deleteSatisfactionReviewMessages(client, userId);
      logger.info('AdminAPI', `Avis de satisfaction de ${userId} retirés de Discord (${result.deleted} supprimés, ${result.cleared} déjà absents, ${result.failed} en échec) par ${user.userId}`);
      await audit({
        action: 'gdpr.delete_reviews',
        targetType: 'user',
        targetId: userId,
        summary: `Avis de satisfaction retirés de Discord (${result.deleted} supprimés, ${result.failed} en échec)`,
        metadata: { deleted: result.deleted, cleared: result.cleared, failed: result.failed },
        outcome: result.failed > 0 ? 'FAILED' : 'OK',
      });
      return reply(c, 200, result);
    } catch (err) {
      logger.error('AdminAPI', 'GDPR satisfaction reviews deletion error:', err);
      return fail(c, err, 'Erreur lors du retrait des avis publiés.', 'AdminAPI');
    }

  }

  // ── RGPD : export des données d'un utilisateur ──────────────────
  // GET /api/admin/gdpr/:userId/preview - résumé (catégories + décomptes)
  // GET /api/admin/gdpr/:userId/export  - archive ZIP complète
  if (parts[2] === 'gdpr' && parts[3] && parts.length === 5 && method === 'GET') {
    const userId = parts[3];
    const action = parts[4];

    if (!/^\d{5,25}$/.test(userId)) {
      return reply(c, 400, { error: 'Identifiant Discord invalide.' });

    }

    if (action !== 'preview' && action !== 'export') {
      return null;
    }

    try {
      const data = await collectUserData(client, userId);

      // Consulter comme exporter les données d'une personne est un traitement
      // de données personnelles : les deux sont tracés.
      if (action === 'preview') {
        await audit({ action: 'gdpr.preview', targetType: 'user', targetId: userId, summary: 'Aperçu RGPD consulté' });
        return reply(c, 200, {
          meta: data.meta,
          identity: data.identity,
          categories: data.categories.map((c) => ({
            key: c.key,
            label: c.label,
            description: c.description,
            count: c.count,
            tables: c.tables.map((t) => ({ key: t.key, label: t.label, count: t.count })),
          })),
        });

      }

      // action === 'export'
      const zip = buildGdprZip(data);
      const safeName = (data.meta.username ?? userId).replace(/[^a-zA-Z0-9_-]/g, '_');
      const filename = `kotbo_rgpd_${safeName}_${new Date().toISOString().slice(0, 10)}.zip`;
      const buffer = Buffer.from(zip);
      const response = c.body(new Uint8Array(buffer), 200, {
        'Content-Type': 'application/zip',
        'Content-Disposition': `attachment; filename="${filename}"`,
        'Content-Length': String(buffer.length),
      });
      logger.info('AdminAPI', `Export RGPD généré pour ${userId} (${data.meta.totalRecords} enregistrements) par ${user.userId}`);
      await audit({
        action: 'gdpr.export',
        targetType: 'user',
        targetId: userId,
        summary: `Export RGPD généré (${data.meta.totalRecords} enregistrements)`,
      });
      return response;

    } catch (err) {
      logger.error('AdminAPI', 'GDPR export error:', err);
      return fail(c, err, "Erreur lors de la génération de l'export RGPD.", 'AdminAPI');

    }
  }

  return null;
}

export function createAdminRouter(client: Client): Hono {
  const router = new Hono();

  const handleAdmin = async (c: Context, next: () => Promise<void>) => {
    const url = new URL(c.req.url);
    try {
      const response = await handleAdminRoutes(c, splitPath(url.pathname), url, client);
      return response ?? next();
    } catch (err) {
      logger.error('AdminAPI', err);
      return reply(c, 500, { error: 'Erreur interne admin' });
    }
  };

  router.all('/api/admin', (c, next) => handleAdmin(c, next));
  router.all('/api/admin/*', (c, next) => handleAdmin(c, next));

  return router;
}
