import { Hono, type Context } from 'hono';
import { createHash, timingSafeEqual } from 'node:crypto';
import type { Client } from 'discord.js';
import { NOTIFICATION_KINDS, type NotificationSeverity } from '@kotbo/contracts';
import { validateGraph, type WorkflowGraph } from '@kotbo/shared';
import { broadcastDashboardStateChange } from '../../shared.js';
import { workflowActorRefusal } from '../../shared/workflowActorGuard.js';
import { collectSaveWarnings, inspectGraphForSave, type WorkflowWarning } from '../../../services/features/workflow/workflowService.js';
import { syncMemberClanFromDcLink } from '../../../services/community/clanService.js';
import { invalidateBannedWordsCache } from '../../../services/moderation/bannedWordsService.js';
import { onLabelsChanged } from '../../../services/moderation/dc/learning.js';
import { invalidateEmojiBans } from '../../../services/moderation/emojiBanService.js';
import { invalidateTagAutomod } from '../../../services/moderation/tagAutomod/tagAutomodService.js';
import { invalidateVisionCache } from '../../../services/moderation/visionService.js';
import { invalidateNetworkScope } from '../../../services/network/networkScope.js';
import { sendDmNow } from '../../../services/notifications/notifyService.js';
import { retireCustomBotIfIneligible } from '../../../services/system/customBotRetire.js';
import { invalidatePlan } from '../../../services/system/planService.js';
import { cache } from '../../../utils/cache.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';

/**
 * Routes appelées par le serveur Rust (`rework-rust`), jamais par un navigateur.
 *
 * Les routes du dashboard réécrites en Rust lisent et écrivent la base
 * elles-mêmes. Elles demandent ici ce que seul ce processus sait faire : prévenir
 * les pages ouvertes (le WebSocket vit ici), vider le cache gardé en mémoire, et
 * juger un graphe d'automatisation avec le catalogue des nœuds, écrire à un
 * membre sur Discord, refaire ce qui suit une écriture (mémoires, AutoMod,
 * apprentissage des doubles comptes, clans). Aucune de ces routes n'écrit la
 * donnée demandée par le dashboard ni ne décide d'un droit d'accès : le serveur
 * Rust l'a fait avant d'appeler.
 *
 * L'appelant prouve qu'il connaît `JWT_SECRET` sans l'envoyer : l'en-tête porte
 * le SHA-256 de `kotbo-internal:<JWT_SECRET>`. Sans `JWT_SECRET` dans
 * l'environnement, tout reste fermé. Le serveur Rust refuse de son côté
 * `/api/internal/*` aux navigateurs.
 */
const SECRET_HEADER = 'x-kotbo-internal-secret';
const LIVE_UPDATE_REASONS = new Set([
  'planning_updated',
  'notifications_updated',
  'events_updated',
  'lottery_updated',
  'drops_updated',
  'seasons_updated',
  'tickets_updated',
  'reputation_updated',
  'clans_updated',
  'nickname_moderation_updated',
  'role_access_updated',
]);
const DISCORD_ID = /^\d{15,25}$/;
const LOG = 'InternalAPI';

function isFromRustServer(given: string | undefined): boolean {
  const secret = process.env.JWT_SECRET;
  if (!secret || !given) return false;
  const expected = Buffer.from(createHash('sha256').update(`kotbo-internal:${secret}`).digest('hex'));
  const sent = Buffer.from(given);
  return sent.length === expected.length && timingSafeEqual(sent, expected);
}

const SEVERITIES: readonly string[] = ['INFO', 'SUCCESS', 'WARNING', 'ERROR', 'CRITICAL'] satisfies NotificationSeverity[];

function isSeverity(value: unknown): value is NotificationSeverity {
  return typeof value === 'string' && SEVERITIES.includes(value);
}

function isDiscordId(value: unknown): value is string {
  return typeof value === 'string' && DISCORD_ID.test(value);
}

/** Un graphe reçu n'a aucune garantie de forme : on n'en garde que les nœuds et les fils. */
function parseGraph(raw: unknown): WorkflowGraph | null {
  if (!raw || typeof raw !== 'object') return null;
  const candidate = raw as { nodes?: unknown; edges?: unknown };
  if (!Array.isArray(candidate.nodes) || !Array.isArray(candidate.edges)) return null;
  return { nodes: candidate.nodes, edges: candidate.edges } as WorkflowGraph;
}

/**
 * Ce que ce processus refait après une écriture du serveur Rust, par nom de
 * donnée : ce que la route du dashboard faisait ici après la même écriture.
 * Porter un module en Rust y ajoute une ligne, pas une route.
 */
const AFTER_WRITE: Record<string, (client: Client, guildId: string, about: Record<string, unknown>) => Promise<void>> = {
  banned_words: afterBannedWordsWrite,
  // Décisions du staff sur les doubles comptes : poids et modèles sont réappris.
  detection_decisions: async (_client, guildId) => onLabelsChanged(guildId),
  linked_accounts: afterAccountsLinked,
  emoji_bans: async (_client, guildId) => {
    invalidateEmojiBans(guildId);
    broadcastDashboardStateChange(guildId, 'emoji_bans_updated');
  },
  tag_automod: async (_client, guildId) => {
    invalidateTagAutomod(guildId);
    broadcastDashboardStateChange(guildId, 'tag_automod_updated');
  },
  // Listes et images de Kotbo Vision : le catalogue du serveur est relu.
  vision_catalogue: async (_client, guildId) => invalidateVisionCache(guildId),
  // Un serveur a rejoint ou quitté un réseau : les portées gardées en mémoire sont relues.
  network_scope: async () => invalidateNetworkScope(),
  plan: afterPlanChanged,
};

/** L'offre d'un serveur a changé : modules et commandes suivent, le bot perso s'arrête s'il n'est plus compris. */
async function afterPlanChanged(_client: Client, guildId: string): Promise<void> {
  await invalidatePlan(guildId);
  await retireCustomBotIfIneligible(guildId);
}

/** Deux comptes reliés partagent le même clan : seul ce processus touche aux rôles Discord. */
async function afterAccountsLinked(_client: Client, guildId: string, about: Record<string, unknown>): Promise<void> {
  const { user1Id, user2Id } = about;
  if (!isDiscordId(user1Id) || !isDiscordId(user2Id)) throw new Error('Comptes liés illisibles.');
  await syncMemberClanFromDcLink(guildId, user1Id, user2Id);
}

/** La liste gardée en mémoire est relue, les pages ouvertes prévenues, AutoMod recopié. */
async function afterBannedWordsWrite(client: Client, guildId: string): Promise<void> {
  invalidateBannedWordsCache(guildId);
  broadcastDashboardStateChange(guildId, 'banned_words_updated');
  const guild = await prisma.guild.findUnique({
    where: { id: guildId },
    select: { nickModDiscordAutoModSync: true },
  });
  if (!guild?.nickModDiscordAutoModSync) return;
  // Sans attendre Discord, comme la route du dashboard.
  void import('../../../services/moderation/autoModService.js')
    .then(({ syncDiscordAutoModProfileRule }) => syncDiscordAutoModProfileRule(client, guildId))
    .catch((err) => {
      logger.error(LOG, `Synchronisation AutoMod Pseudos impossible pour ${guildId} :`, err);
    });
}

async function readJson(c: Context): Promise<Record<string, unknown>> {
  const body: unknown = await c.req.json().catch(() => null);
  return body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
}

export function createInternalRouter(client: Client) {
  const router = new Hono();

  // 404 et non 403 : rien ne dit à un curieux que ces routes existent.
  router.use('/api/internal/*', async (c, next) => {
    if (!isFromRustServer(c.req.header(SECRET_HEADER))) return c.json({ error: 'Not found' }, 404);
    await next();
  });

  // POST /api/internal/live-updates : { guildId, reason }
  router.post('/api/internal/live-updates', async (c) => {
    const { guildId, reason } = await readJson(c);
    if (!isDiscordId(guildId) || typeof reason !== 'string' || !LIVE_UPDATE_REASONS.has(reason)) {
      return c.json({ error: 'Mise à jour inconnue.' }, 400);
    }
    broadcastDashboardStateChange(guildId, reason);
    return c.body(null, 204);
  });

  // POST /api/internal/guild-cache/forget : { guildId }
  // Après une écriture faite en Rust : ce que ce processus garde en mémoire sur
  // le serveur est relu, comme après une écriture faite ici.
  router.post('/api/internal/guild-cache/forget', async (c) => {
    const { guildId } = await readJson(c);
    if (!isDiscordId(guildId)) return c.json({ error: 'Serveur inconnu.' }, 400);
    await cache.invalidateGuild(guildId);
    return c.body(null, 204);
  });

  // POST /api/internal/notifications/deliver : { guildId, userId, kind, title, message, severity, link }
  // Le MP d'une notification obligatoire ou urgente, que le serveur Rust a déjà
  // écrite dans la boîte. Un MP refusé (MP fermés) n'est pas une erreur : 204.
  router.post('/api/internal/notifications/deliver', async (c) => {
    const { guildId, userId, kind, title, message, severity, link } = await readJson(c);
    if (!isDiscordId(guildId) || !isDiscordId(userId) || typeof kind !== 'string' || !Object.hasOwn(NOTIFICATION_KINDS, kind)
      || typeof title !== 'string' || typeof message !== 'string' || !isSeverity(severity)
      || (link !== null && link !== undefined && typeof link !== 'string')) {
      return c.json({ error: 'Notification illisible.' }, 400);
    }
    try {
      await sendDmNow(userId, { guildId, kind, title, message, severity, link: link ?? null });
      return c.body(null, 204);
    } catch (err) {
      logger.error(LOG, `MP de la notification « ${kind} » impossible :`, err);
      return c.json({ error: 'Envoi impossible.' }, 500);
    }
  });

  // POST /api/internal/data-changed : { guildId, what, about? }
  // Après une écriture faite en Rust sur une donnée que ce processus garde en
  // mémoire ou recopie sur Discord.
  router.post('/api/internal/data-changed', async (c) => {
    const { guildId, what, about } = await readJson(c);
    const afterWrite = typeof what === 'string' && Object.hasOwn(AFTER_WRITE, what) ? AFTER_WRITE[what] : undefined;
    if (!isDiscordId(guildId) || !afterWrite) return c.json({ error: 'Donnée inconnue.' }, 400);
    try {
      await afterWrite(client, guildId, about && typeof about === 'object' ? (about as Record<string, unknown>) : {});
      return c.body(null, 204);
    } catch (err) {
      logger.error(LOG, `Suite de l'écriture « ${String(what)} » impossible :`, err);
      return c.json({ error: 'Suite impossible.' }, 500);
    }
  });

  // POST /api/internal/tag-automod/check-pattern : { pattern }
  // Une règle « expression régulière » est lue par ce processus : lui seul dit
  // si elle s'écrit correctement.
  router.post('/api/internal/tag-automod/check-pattern', async (c) => {
    const { pattern } = await readJson(c);
    if (typeof pattern !== 'string') return c.json({ error: 'Motif illisible.' }, 400);
    try {
      new RegExp(pattern, 'iu');
      return c.json({ valid: true });
    } catch {
      return c.json({ valid: false });
    }
  });

  // POST /api/internal/workflows/validate : { graph }
  router.post('/api/internal/workflows/validate', async (c) => {
    const graph = parseGraph((await readJson(c)).graph);
    if (!graph) return c.json({ error: 'Graphe invalide' }, 400);
    return c.json({ issues: validateGraph(graph) });
  });

  // POST /api/internal/workflows/check : { guildId, graph, actorUserId }
  // Tout ce que l'enregistrement d'une automatisation vérifie, sans l'écrire.
  // `actorUserId` absent : l'auteur est administrateur, rien ne lui est refusé.
  router.post('/api/internal/workflows/check', async (c) => {
    const { guildId, graph: rawGraph, actorUserId } = await readJson(c);
    const graph = parseGraph(rawGraph);
    if (!isDiscordId(guildId) || !graph) return c.json({ error: 'Graphe invalide' }, 400);
    if (actorUserId !== undefined && actorUserId !== null && !isDiscordId(actorUserId)) {
      return c.json({ error: 'Auteur inconnu.' }, 400);
    }
    try {
      const refusal = isDiscordId(actorUserId) ? await workflowActorRefusal(client, guildId, actorUserId, graph) : null;
      const { issues, trigger } = inspectGraphForSave(graph);
      let warnings: WorkflowWarning[] = [];
      const guild = client.guilds.cache.get(guildId);
      if (guild && trigger) {
        warnings = await collectSaveWarnings(guild, graph).catch((err) => {
          logger.warn(LOG, "Vérification à l'enregistrement impossible :", err);
          return [];
        });
      }
      return c.json({ refusal, issues, trigger, warnings });
    } catch (err) {
      logger.error(LOG, 'Vérification du graphe impossible :', err);
      return c.json({ error: 'Vérification impossible.' }, 500);
    }
  });

  return router;
}
