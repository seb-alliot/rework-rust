import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { ContentfulStatusCode } from 'hono/utils/http-status';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { getOrCreateEconomyConfig, getRpgRules } from '../../../services/features/economyService.js';
import { getGuildName, pushAudit, resolveMemberFeatureAccess } from '../../shared.js';
import {
  grantTitle,
  revokeTitle,
  TitleError,
} from '../../../services/features/rpg/rpgTitleService.js';
import {
  getOpenRaid,
  getRaidRecap,
  getRaidState,
  listGuildRaidBosses,
  listRaidHistory,
  listRaidTeams,
  RaidError,
  seedGuildRaidBosses,
  startRaidNow,
} from '../../../services/features/rpg/rpgRaidService.js';
import { announceOpenRaid } from '../../../services/features/rpg/rpgRaidPanel.js';
import { RAID_SPELLS } from '../../../services/features/rpg/rpgRaidContent.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import {
  DungeonError,
  deleteGuildDungeon,
  listDungeonBossChoices,
  listGuildDungeons,
  saveGuildDungeon,
  setGuildDungeonEnabled,
} from '../../../services/features/rpg/rpgDungeonService.js';
import { DUNGEON_FLOORS_MAX, type DungeonInput } from '../../../services/features/rpg/rpgDungeonPolicy.js';
import {
  TowerError,
  getTowerDashboard,
  previewTowerFloor,
  simulateTower,
} from '../../../services/features/rpg/rpgTowerService.js';
import {
  ClanTowerError,
} from '../../../services/features/rpg/rpgClanTowerService.js';

type DomainError = abstract new (...args: never[]) => Error & { status: number };

/** Erreur métier du RPG : son statut et son message valent réponse. */
function rpgFailure(c: Context, err: unknown, fallback: string, ...kinds: DomainError[]): Response {
  if (kinds.some((kind) => err instanceof kind)) {
    const known = err as Error & { status: number };
    return send(c, { error: known.message }, known.status as ContentfulStatusCode);
  }
  logger.error('EconomyAPI', fallback, err);
  return fail(c, err, fallback, 'EconomyAPI');
}

/** Trace d'une action du staff sur le RPG. */
function rpgAudit(c: Context, client: Client, action: string, details: string) {
  const guildId = c.req.param('guildId')!;
  const user = c.var.dashboardUser;
  return pushAudit(guildId, {
    user: `${user.username} (${user.userId})`,
    action,
    context: getGuildName(client, guildId),
    module: 'Économie',
    eventType: 'Manuel',
    details,
    channelId: null
  });
}

export function createEconomyRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  // Masquer la section dans la navigation ne suffit pas : l'API doit aussi
  // refuser un staff à qui le rôle interdit la page.
  const economyAccess = createMiddleware(async (c, next) => {
    const featureAccess = await resolveMemberFeatureAccess(client, c.req.param('guildId')!, c.var.effectiveAccess, c.var.dashboardUser.userId);
    if (!featureAccess.economy?.canView) {
      return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès à cette section.' }, 403);
    }
    await next();
  });
  const gate = [...guildRoute(client), economyAccess] as const;

  // POST   /api/dashboard/guilds/:guildId/economy/titles/:titleId/owners           { userId }
  // DELETE /api/dashboard/guilds/:guildId/economy/titles/:titleId/owners/:userId
  router.on(['POST', 'DELETE'], [`${base}/economy/titles/:titleId/owners`, `${base}/economy/titles/:titleId/owners/:userId`], ...gate, async (c) => {
    const guildId = c.req.param('guildId')!;
    const grantsOwner = c.req.method === 'POST' && !c.req.param('userId');
    const revokesOwner = c.req.method === 'DELETE' && !!c.req.param('userId');
    if (!grantsOwner && !revokesOwner) return send(c, { error: 'Route introuvable' }, 404);
    try {
      const titleId = c.req.param('titleId')!;
      const title = await prisma.rpgTitle.findUnique({ where: { id: titleId } });
      if (!title || (title.guildId !== guildId && !(await prisma.rpgTitle.findFirst({ where: { id: titleId, guildId }, select: { id: true } })))) {
        return send(c, { error: 'Titre introuvable.' }, 404);
      }

      const userId = grantsOwner
        ? (await readBody<{ userId?: string }>(c))?.userId
        : c.req.param('userId');
      if (!userId || !/^\d{17,20}$/.test(userId)) {
        return send(c, { error: 'Membre invalide.' }, 400);
      }
      const profile = await prisma.rpgProfile.findUnique({ where: { guildId_userId: { guildId, userId } }, select: { id: true } });
      if (!profile) {
        return send(c, { error: "Ce membre n'a pas encore de personnage RPG." }, 404);
      }

      if (grantsOwner) {
        const granted = await grantTitle(profile.id, titleId);
        if (!granted) {
          return send(c, { error: 'Ce membre possède déjà ce titre.' }, 409);
        }
      } else {
        await revokeTitle(profile.id, titleId);
      }

      await rpgAudit(c, client, grantsOwner ? 'Attribution titre RPG' : 'Retrait titre RPG', `${title.name} - membre ${userId}`);
      return send(c, { success: true });
    } catch (err) {
      return rpgFailure(c, err, "Erreur lors de l'attribution du titre.", TitleError);
    }
  });

  router.get(`${base}/economy/dungeons`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const [dungeons, bosses] = await Promise.all([listGuildDungeons(guildId), listDungeonBossChoices(guildId)]);
      const discordGuild = client.guilds.cache.get(guildId);
      const withFirstClear = dungeons.map((dungeon) => ({
        ...dungeon,
        firstClear: dungeon.firstClearUserId
          ? {
            userId: dungeon.firstClearUserId,
            displayName: discordGuild?.members.cache.get(dungeon.firstClearUserId)?.displayName
              ?? client.users.cache.get(dungeon.firstClearUserId)?.username
              ?? null,
            at: dungeon.firstClearAt,
          }
          : null,
      }));
      return send(c, { dungeons: withFirstClear, bosses, limits: { floorsMax: DUNGEON_FLOORS_MAX, dungeonsMax: (await getRpgRules(guildId)).dungeonsPerGuildMax } });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de la récupération des donjons.', DungeonError);
    }
  });

  router.post(`${base}/economy/dungeons`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const body = await readBody<DungeonInput & { id?: string }>(c);
      if (!body) {
        return send(c, { error: 'Corps de requête manquant.' }, 400);
      }
      const { dungeon, created } = await saveGuildDungeon(client, guildId, body, body.id || undefined);
      await rpgAudit(c, client, created ? 'Création donjon RPG' : 'Modification donjon RPG', `${dungeon.name} (${dungeon.bossNames.length} étages)`);
      return send(c, { dungeon });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de la sauvegarde du donjon.', DungeonError);
    }
  });

  router.on(['PATCH', 'DELETE'], `${base}/economy/dungeons/:id`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const id = c.req.param('id');
    try {
      const dungeonId = id;
      if (c.req.method === 'PATCH') {
        const body = await readBody<{ enabled?: boolean }>(c);
        if (!body || typeof body.enabled !== 'boolean') {
          return send(c, { error: "Champ « enabled » manquant." }, 400);
        }
        const dungeon = await setGuildDungeonEnabled(guildId, dungeonId, body.enabled);
        await rpgAudit(c, client, body.enabled ? 'Ouverture donjon RPG' : 'Fermeture donjon RPG', dungeon.name);
        return send(c, { dungeon });
      }
      const { dungeon, settledRuns } = await deleteGuildDungeon(guildId, dungeonId);
      await rpgAudit(c, client,
        'Suppression donjon RPG',
        settledRuns > 0 ? `${dungeon.name} (${settledRuns} partie(s) en cours soldée(s))` : dungeon.name,
      );
      return send(c, { success: true, settledRuns });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de la mise à jour du donjon.', DungeonError);
    }
  });

  router.get(`${base}/economy/tower`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const dashboard = await getTowerDashboard(guildId);
      const discordGuild = client.guilds.cache.get(guildId);
      const who = (userId: string) => {
        const member = discordGuild?.members.cache.get(userId);
        const user = member?.user ?? client.users.cache.get(userId);
        return {
          displayName: member?.displayName ?? user?.username ?? userId,
          avatarUrl: member?.displayAvatarURL({ size: 64 }) ?? user?.displayAvatarURL({ size: 64 }) ?? null,
        };
      };
      const leaderboard = dashboard.leaderboard.map((entry) => ({ ...entry, ...who(entry.userId) }));
      const daily = { ...dashboard.daily, leaderboard: dashboard.daily.leaderboard.map((entry) => ({ ...entry, ...who(entry.userId) })) };
      return send(c, { ...dashboard, leaderboard, daily });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de la récupération de la Tour.', TowerError, ClanTowerError);
    }
  });

  router.post(`${base}/economy/tower/preview`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const body = await readBody<{ layout?: unknown; floor?: unknown }>(c);
      if (!body) {
        return send(c, { error: 'Corps de requête manquant.' }, 400);
      }
      return send(c, { image: await previewTowerFloor(guildId, body) });
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de l\'aperçu de l\'étage.', TowerError, ClanTowerError);
    }
  });

  router.post(`${base}/economy/tower/simulate`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      const body = await readBody<{ className?: unknown; runs?: unknown; skills?: unknown; heatMask?: unknown }>(c).catch(() => null);
      return send(c, await simulateTower(guildId, body ?? {}));
    } catch (err) {
      return rpgFailure(c, err, 'Erreur lors de la simulation.', TowerError, ClanTowerError);
    }
  });

  router.get(`${base}/economy/raid`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    try {
      // Le catalogue livré est déposé à la première consultation : sans ça, une page de
      // réglage vide donnerait l'impression qu'il faut tout écrire soi-même.
      await seedGuildRaidBosses(guildId);
      const [bosses, state, recap, history] = await Promise.all([
        listGuildRaidBosses(guildId),
        getRaidState(guildId),
        // Sans borne d'âge : côté réglages, le bilan de la dernière fenêtre reste tant
        // que la suivante n'a pas ouvert, puisque c'est sur lui qu'on ajuste la prochaine.
        getRaidRecap(guildId),
        // L'historique, lui, ne périme pas : sans lui l'onglet se vidait dès que le
        // bilan expirait, sans plus rien dire des semaines passées.
        listRaidHistory(guildId),
      ]);

      // Le bilan ne porte que des identifiants : la page afficherait sinon une colonne de
      // nombres, là où le classement d'un raid n'a d'intérêt qu'avec des noms.
      // Un raid en cours chasse le bilan du précédent : c'est celui qui tourne qui
      // intéresse, et les deux côte à côte se confondraient.
      const discordGuild = client.guilds.cache.get(guildId);
      const recapWithNames = recap && !state.open && {
        ...recap,
        strikers: recap.strikers.map((striker) => ({
          ...striker,
          displayName: discordGuild?.members.cache.get(striker.userId)?.displayName
            ?? `Utilisateur ${striker.userId}`,
        })),
      };

      return send(c, {
        bosses,
        spells: RAID_SPELLS,
        state: {
          enabled: state.enabled,
          teamMode: state.teamMode,
          nextOpensAt: state.nextOpensAt,
          open: state.open,
          teams: state.open ? await listRaidTeams(state.open.id) : [],
        },
        recap: recapWithNames || null,
        history,
      });
    } catch (err) {
      logger.error('EconomyAPI', 'Error fetching raid:', err);
      return fail(c, err, 'Erreur lors de la récupération du raid.', 'EconomyAPI');
    }
  });

  router.post(`${base}/economy/raid/start`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = `${user.username} (${user.userId})`;
    try {
      const config = await getOrCreateEconomyConfig(guildId);
      const { id } = await startRaidNow(guildId, config);

      // L'annonce part tout de suite : le cycle l'aurait publiée, mais jusqu'à une
      // minute plus tard, et un lancement manuel se fait justement parce que l'équipe
      // est là maintenant.
      const raid = await getOpenRaid(guildId);
      if (raid) {
        await announceOpenRaid(client, raid, config.raidAnnounce, config.raidRoleId);
      }

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Lancement manuel du raid',
        context: getGuildName(client, guildId),
        module: 'Économie',
        eventType: 'Manuel',
        details: raid ? `${raid.bossName} jusqu'au ${raid.closesAt.toISOString()}` : id,
        channelId: null
      });

      return send(c, { success: true, raid });
    } catch (err) {
      if (err instanceof RaidError) {
        return send(c, { error: err.message }, err.status);
      }
      logger.error('EconomyAPI', 'Error starting raid:', err);
      return fail(c, err, 'Erreur lors du lancement du raid.', 'EconomyAPI');
    }
  });

  return router;
}

