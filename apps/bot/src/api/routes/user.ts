import { Hono } from 'hono';
import crypto from 'node:crypto';
import { Client } from 'discord.js';
import { logger } from '../../utils/logger.js';
import {
  checkRateLimit,
  rankCardPreviewRateLimiter,
} from '../shared.js';
import prisma from '../../utils/db.js';
import { fetchExternal } from '../../utils/http.js';
import { normalizeRankCardCustomization, type LevelCurve } from '@kotbo/shared';
import { evaluateAchievements, grantSecretAchievement, ManualAchievementError } from '../../services/progression/achievementService.js';
import { getGuildLevelCurve, getLevelFromXp, renderRankCard } from '../../services/progression/levelingService.js';
import { ensureMemberProfiles } from '../../services/progression/memberProfileSync.js';
import { getCurrentInstance, isWhiteLabelInstance } from '../../utils/instanceContext.js';
import { isDomainOnlyElsewhere, isOutOfDomainScope } from '../../services/system/customDomain.js';
import { dashboardAuth, fail, readBody, send } from '../hono/dashboard/kit.js';
// Repli de l'aperçu quand aucune progression réelle n'est disponible : la
// personnalisation est globale, la progression dépend du serveur.
const PREVIEW_LEVEL = 12;
const PREVIEW_XP = 16_800;
const PREVIEW_RANK = 7;

/**
 * Progression du membre dans le serveur sélectionné, pour que l'aperçu montre
 * la carte telle qu'elle sortira de `/rank`.
 *
 * Contrairement à `getMemberRankData`, on ne charge pas tout le classement de
 * la guilde : deux requêtes indexées suffisent, et l'aperçu est rendu à chaque
 * pause de frappe. L'absence de ligne vaut absence de progression, donc repli
 * sur les valeurs d'exemple - c'est aussi ce qui empêche de sonder un serveur
 * où le membre n'a jamais écrit.
 *
 * À XP égal, compter les membres strictement devant donne le même rang à tous
 * les ex æquo, là où `getMemberRankData` les départage par l'ordre que rend la
 * base. L'aperçu peut donc afficher un rang inférieur d'un cran à celui de
 * `/rank` sur une égalité : le classement de `/rank` n'étant lui-même pas
 * déterministe dans ce cas, mieux vaut ici une valeur stable.
 */
async function resolvePreviewProgression(
  userId: string,
  rawGuildId: unknown,
): Promise<{ level: number; xp: number; rank: number; curve: LevelCurve } | null> {
  if (typeof rawGuildId !== 'string' || !/^\d{17,20}$/.test(rawGuildId)) return null;

  try {
    const memberLevel = await prisma.memberLevel.findUnique({
      where: { guildId_userId: { guildId: rawGuildId, userId } },
      select: { xp: true },
    });
    if (!memberLevel) return null;

    const ahead = await prisma.memberLevel.count({
      where: { guildId: rawGuildId, xp: { gt: memberLevel.xp } },
    });

    const curve = await getGuildLevelCurve(rawGuildId);
    return { level: getLevelFromXp(memberLevel.xp, curve), xp: memberLevel.xp, rank: ahead + 1, curve };
  } catch (err) {
    logger.warn('API', `Progression d'aperçu illisible pour ${userId}:`, err);
    return null;
  }
}

export type DiscordOAuthGuild = {
  id: string;
  name: string;
  icon: string | null;
  owner: boolean;
  permissions: string;
};

type CachedGuilds = {
  guilds: DiscordOAuthGuild[];
  fetchedAt: number;
};

const OAUTH_GUILDS_CACHE_TTL_MS = 60_000;
const OAUTH_GUILDS_STALE_TTL_MS = 10 * 60_000;
const oauthGuildsCache = new Map<string, CachedGuilds>();
const oauthGuildsInFlight = new Map<string, Promise<DiscordOAuthGuild[]>>();

export function clearOAuthGuildsCache(): void {
  oauthGuildsCache.clear();
  oauthGuildsInFlight.clear();
}

function hashToken(token: string): string {
  return crypto.createHash('sha256').update(token).digest('hex');
}

async function fetchOAuthGuildsFromDiscord(accessToken: string): Promise<DiscordOAuthGuild[]> {
  const guilds: DiscordOAuthGuild[] = [];
  let after: string | null = null;
  const MAX_RETRIES = 2;

  for (;;) {
    const params = new URLSearchParams({ limit: '200', with_counts: 'false' });
    if (after) params.set('after', after);
    const url = `https://discord.com/api/v10/users/@me/guilds?${params.toString()}`;

    let response: Response | null = null;
    let attempt = 0;

    while (attempt <= MAX_RETRIES) {
      attempt++;
      response = await fetchExternal(url, {
        headers: { Authorization: `Bearer ${accessToken}` },
      });

      if (response.status === 429) {
        let retryAfterMs = 1000;
        try {
          const body = (await response.json()) as { retry_after?: number };
          if (typeof body?.retry_after === 'number' && body.retry_after > 0) {
            retryAfterMs = Math.ceil(body.retry_after * 1000);
          }
        } catch {
          const header = response.headers.get('retry-after');
          if (header) {
            const parsed = parseFloat(header);
            if (!Number.isNaN(parsed) && parsed > 0) retryAfterMs = Math.ceil(parsed * 1000);
          }
        }
        const waitMs = Math.min(Math.max(retryAfterMs, 500), 3000);
        logger.warn(
          'DashboardAPI',
          `Discord OAuth guilds 429 rate limit, attente de ${waitMs}ms (tentative ${attempt}/${MAX_RETRIES + 1})`,
        );
        await new Promise((resolve) => setTimeout(resolve, waitMs));
        continue;
      }

      break;
    }

    if (!response || !response.ok) {
      throw new Error(`Discord guilds API: ${response?.status ?? 'unknown'}`);
    }

    const page = (await response.json()) as DiscordOAuthGuild[];
    guilds.push(...page);
    if (page.length < 200) return guilds;
    after = page[page.length - 1]?.id ?? null;
    if (!after) return guilds;
  }
}

export async function fetchOAuthGuilds(accessToken: string, forceFresh = false): Promise<DiscordOAuthGuild[]> {
  const tokenKey = hashToken(accessToken);
  const now = Date.now();
  const cached = oauthGuildsCache.get(tokenKey);

  if (!forceFresh && cached && now - cached.fetchedAt < OAUTH_GUILDS_CACHE_TTL_MS) {
    return cached.guilds;
  }

  const inFlight = oauthGuildsInFlight.get(tokenKey);
  if (inFlight) {
    return inFlight;
  }

  if (oauthGuildsCache.size > 500) {
    for (const [key, entry] of oauthGuildsCache.entries()) {
      if (now - entry.fetchedAt > OAUTH_GUILDS_STALE_TTL_MS) {
        oauthGuildsCache.delete(key);
      }
    }
  }

  const promise = (async () => {
    try {
      const freshGuilds = await fetchOAuthGuildsFromDiscord(accessToken);
      oauthGuildsCache.set(tokenKey, { guilds: freshGuilds, fetchedAt: Date.now() });
      return freshGuilds;
    } catch (err) {
      if (cached && Date.now() - cached.fetchedAt < OAUTH_GUILDS_STALE_TTL_MS) {
        logger.warn(
          'DashboardAPI',
          `Échec Discord OAuth (${String(err)}), utilisation du cache stale (${Math.round((Date.now() - cached.fetchedAt) / 1000)}s)`,
        );
        return cached.guilds;
      }
      throw err;
    }
  })();

  oauthGuildsInFlight.set(tokenKey, promise);
  try {
    return await promise;
  } finally {
    oauthGuildsInFlight.delete(tokenKey);
  }
}

/**
 * Les serveurs ou le bot se trouve reellement, tous fragments confondus.
 *
 * `client.guilds.cache` ne connait que les serveurs du fragment qui repond
 * a l'appel : des deux fragments, chacun declarait absents les serveurs de
 * l'autre. La liste proposait donc de reinviter un bot deja present, et le
 * tableau de bord d'un de ces serveurs s'ouvrait sur un bot qu'il croyait
 * parti.
 *
 * Sur une instance sans fragmentation, `client.shard` est nul et le cache
 * local fait foi - il est alors complet. Un fragment injoignable fait
 * retomber sur ce meme cache plutot que de vider la liste.
 */
async function resolvePresentGuildIds(client: Client): Promise<Set<string>> {
  const sharding = client.shard;
  if (!sharding) return new Set(client.guilds.cache.keys());

  try {
    const perShard = await sharding.broadcastEval((shardClient) => [...shardClient.guilds.cache.keys()]);
    return new Set(perShard.flat());
  } catch (err) {
    logger.warn('API', 'Presence du bot lue sur le seul fragment courant :', err);
    return new Set(client.guilds.cache.keys());
  }
}

/** Serveurs que la personne partage avec le bot, d'apres sa liste OAuth. */
export async function resolveMutualGuildIds(client: Client, discordToken: string): Promise<string[]> {
  const [oauthGuilds, presentGuildIds] = await Promise.all([
    fetchOAuthGuilds(discordToken),
    resolvePresentGuildIds(client),
  ]);
  return oauthGuilds.filter((guild) => presentGuildIds.has(guild.id)).map((guild) => guild.id);
}

/**
 * Ouvre les fiches manquantes des serveurs partages. Rien ne doit attendre ni
 * echouer a cause d'elle : l'appelant ne l'attend pas.
 */
export async function syncMutualMemberProfiles(
  client: Client,
  userId: string,
  discordToken: string | null | undefined,
  options: { force?: boolean } = {},
): Promise<void> {
  if (!discordToken) return;
  try {
    const guildIds = await resolveMutualGuildIds(client, discordToken);
    await ensureMemberProfiles(client, userId, guildIds, options);
  } catch (err) {
    logger.warn('API', `Fiches de membre non synchronisees pour ${userId}:`, err);
  }
}

export function createUserRouter(client: Client) {
  const router = new Hono();

  // Toutes les routes /api/user/* requièrent une session active.
  router.use('/api/user/*', dashboardAuth);

  // POST /api/user/rank-card/preview - rendu réel, pour éviter de réimplémenter
  // le dessin de la carte côté dashboard.
  router.post('/api/user/rank-card/preview', async (c) => {
    const user = c.var.dashboardUser;
    if (!checkRateLimit(rankCardPreviewRateLimiter, user.userId, 120, 60 * 1000)) {
      return send(c, { error: "Trop d'aperçus demandés. Patientez une minute avant de réessayer." }, 429);
    }

    try {
      const body = await readBody<{ guildId?: unknown; locale?: string }>(c);
      const achievements = await evaluateAchievements(user.userId);
      const customization = normalizeRankCardCustomization(body, new Set(achievements.unlocked.map((entry) => entry.id)));
      const progression = await resolvePreviewProgression(user.userId, body?.guildId);
      const buffer = await renderRankCard(
        {
          userId: user.userId,
          displayName: user.username ?? 'Membre',
          username: user.username ?? 'membre',
          discriminator: '0',
          avatarUrl: user.avatar
            ? `https://cdn.discordapp.com/avatars/${user.userId}/${user.avatar}.png?size=256`
            : 'https://cdn.discordapp.com/embed/avatars/0.png',
          status: 'online',
        },
        progression?.level ?? PREVIEW_LEVEL,
        progression?.xp ?? PREVIEW_XP,
        progression?.rank ?? PREVIEW_RANK,
        body?.locale === 'en' ? 'en' : 'fr',
        customization,
        progression?.curve,
      );

      return c.body(new Uint8Array(buffer), 200, {
        'Content-Type': 'image/png',
        'Cache-Control': 'no-store',
        'X-Rank-Card-Preview': progression ? 'real' : 'sample',
      });
    } catch (err) {
      logger.error('API', `Erreur d'aperçu de la carte de rang pour ${user.userId}:`, err);
      return fail(c, err, 'Une erreur interne est survenue', 'API');
    }
  });

  // POST /api/user/rank-card/secrets/:achievementId - succès secret, débloqué
  // par un geste caché du dashboard (attraper le traîneau du Père Noël).
  // `unlocked` n'est vrai qu'à la première fois.
  router.post('/api/user/rank-card/secrets/:achievementId', async (c) => {
    const user = c.var.dashboardUser;
    try {
      const unlocked = await grantSecretAchievement(user.userId, c.req.param('achievementId'));
      return send(c, { unlocked });
    } catch (err) {
      if (err instanceof ManualAchievementError) return send(c, { error: err.message }, err.status);
      logger.error('API', `Erreur de déblocage d'un succès secret pour ${user.userId}:`, err);
      return fail(c, err, 'Une erreur interne est survenue', 'API');
    }
  });

  // Serveurs dont la personne est membre, droits ou non : `/api/user/guilds` ne rend que ceux où elle a
  // accès au dashboard, ce qui laissait un simple membre sans serveur sur son Wrapped.
  router.get('/api/user/member-guilds', async (c) => {
    const user = c.var.dashboardUser;
    try {
      if (!user.discordToken) return send(c, { guilds: [] });
      const [oauthGuilds, presentGuildIds] = await Promise.all([
        fetchOAuthGuilds(user.discordToken),
        resolvePresentGuildIds(client),
      ]);
      const mine = oauthGuilds.filter((g) => presentGuildIds.has(g.id) && !isOutOfDomainScope(g.id) && !isDomainOnlyElsewhere(g.id));
      const tracked = await prisma.guild.findMany({
        where: {
          id: { in: mine.map((g) => g.id) },
          analyticsEnabled: true,
          ...(isWhiteLabelInstance() ? { instanceId: getCurrentInstance().id } : {}),
        },
        select: { id: true },
      });
      const trackedIds = new Set(tracked.map((g) => g.id));
      const guilds = mine
        .filter((g) => trackedIds.has(g.id))
        .map((g) => ({ id: g.id, name: g.name, icon: g.icon ?? null }))
        .sort((a, b) => a.name.localeCompare(b.name, 'fr'));
      return send(c, { guilds });
    } catch (err) {
      logger.error('API', 'Unexpected error in /api/user/member-guilds:', err);
      return fail(c, err, 'Une erreur interne est survenue', 'API');
    }
  });

  return router;
}
