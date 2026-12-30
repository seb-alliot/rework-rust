import { Hono, type Context } from 'hono';
import { createHash, randomUUID, timingSafeEqual } from 'node:crypto';
import { ActivityType, ButtonBuilder, ButtonStyle, type Client } from 'discord.js';
import { NOTIFICATION_KINDS, type NotificationSeverity } from '@kotbo/contracts';
import { kotboEventBus, type KotboEventMap, type KotboEventName } from '@kotbo/core';
import { validateGraph, type WorkflowGraph } from '@kotbo/shared';
import { broadcastDashboardStateChange } from '../../shared.js';
import { workflowActorRefusal } from '../../shared/workflowActorGuard.js';
import { collectSaveWarnings, inspectGraphForSave, type WorkflowWarning } from '../../../services/features/workflow/workflowService.js';
import { sendDmNow } from '../../../services/notifications/notifyService.js';
import { annoncerIntentionVocale, prendreIntentionVocale } from '../../../services/moderation/voiceIntentRegistry.js';
import { refreshAchievementsInBackground } from '../../../services/progression/achievementService.js';
import { cache } from '../../../utils/cache.js';
import { logger } from '../../../utils/logger.js';
import { AFTER_WRITE, isDiscordId } from './afterRustWrite.js';
import { registerAnalyticsRoutes } from './analyticsForRust.js';
import { registerLevelingRoutes } from './levelingForRust.js';
import { registerLogsRoutes } from './logsForRust.js';
import { registerAutomodRoutes } from './automodForRust.js';
import { registerTempVoiceRoutes } from './tempVoiceForRust.js';
import { registerWelcomeRoutes } from './welcomeForRust.js';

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
  'tournament_updated',
  'clan_bets_updated',
  'meetings_updated',
  'sanctions_updated',
  'starboard_updated',
  'suggestions_updated',
  'audit_logs_updated',
  'absence_decided',
  'member_banned',
  'member_kicked',
  'member_timeout',
  'member_warned',
  'dashboard_state_changed',
]);
const EVENT_NAME = /^[a-z]+(?::[a-z_-]+)+$/;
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

const BUTTON_STYLES = {
  PRIMARY: ButtonStyle.Primary,
  SECONDARY: ButtonStyle.Secondary,
  SUCCESS: ButtonStyle.Success,
  DANGER: ButtonStyle.Danger,
} as const;

/** Les boutons d'un MP, auxquels ce processus répond ; `null` si l'un d'eux est illisible. */
function parseButtons(raw: unknown): ButtonBuilder[] | null {
  if (raw === undefined || raw === null) return [];
  if (!Array.isArray(raw)) return null;
  const buttons: ButtonBuilder[] = [];
  for (const item of raw as unknown[]) {
    const { customId, label, style } = (item ?? {}) as Record<string, unknown>;
    if (typeof customId !== 'string' || typeof label !== 'string' || typeof style !== 'string' || !Object.hasOwn(BUTTON_STYLES, style)) return null;
    buttons.push(new ButtonBuilder().setCustomId(customId).setLabel(label).setStyle(BUTTON_STYLES[style as keyof typeof BUTTON_STYLES]));
  }
  return buttons;
}

/** Un graphe reçu n'a aucune garantie de forme : on n'en garde que les nœuds et les fils. */
function parseGraph(raw: unknown): WorkflowGraph | null {
  if (!raw || typeof raw !== 'object') return null;
  const candidate = raw as { nodes?: unknown; edges?: unknown };
  if (!Array.isArray(candidate.nodes) || !Array.isArray(candidate.edges)) return null;
  return { nodes: candidate.nodes, edges: candidate.edges } as WorkflowGraph;
}

async function readJson(c: Context): Promise<Record<string, unknown>> {
  const body: unknown = await c.req.json().catch(() => null);
  return body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
}

/** De quoi retirer chaque annonce vocale du bot Rust, le temps qu'elle vit. */
const voiceAnnouncements = new Map<string, () => void>();

export function createInternalRouter(client: Client) {
  const router = new Hono();

  // 404 et non 403 : rien ne dit à un curieux que ces routes existent.
  router.use('/api/internal/*', async (c, next) => {
    if (!isFromRustServer(c.req.header(SECRET_HEADER))) return c.json({ error: 'Not found' }, 404);
    await next();
  });

  registerWelcomeRoutes(router, client, readJson);
  registerTempVoiceRoutes(router, readJson);
  registerAutomodRoutes(router, readJson);
  registerAnalyticsRoutes(router, readJson);
  registerLevelingRoutes(router, client, readJson);
  registerLogsRoutes(router, client, readJson);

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

  // POST /api/internal/notifications/deliver : { guildId, userId, kind, title, message, severity, link, buttons? }
  // Le MP d'une notification obligatoire ou urgente, que le serveur Rust a déjà
  // écrite dans la boîte. Un MP refusé (MP fermés) n'est pas une erreur : 204.
  router.post('/api/internal/notifications/deliver', async (c) => {
    const { guildId, userId, kind, title, message, severity, link, buttons: rawButtons } = await readJson(c);
    const buttons = parseButtons(rawButtons);
    if (!buttons || !isDiscordId(guildId) || !isDiscordId(userId) || typeof kind !== 'string' || !Object.hasOwn(NOTIFICATION_KINDS, kind)
      || typeof title !== 'string' || typeof message !== 'string' || !isSeverity(severity)
      || (link !== null && link !== undefined && typeof link !== 'string')) {
      return c.json({ error: 'Notification illisible.' }, 400);
    }
    try {
      await sendDmNow(userId, { guildId, kind, title, message, severity, link: link ?? null }, buttons);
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

  // POST /api/internal/events/announce : { event, payload }
  // Un événement métier né d'une écriture faite en Rust. Les automatisations, les
  // quêtes et les succès l'écoutent sur le bus de ce processus, comme s'il venait d'ici.
  router.post('/api/internal/events/announce', async (c) => {
    const { event, payload } = await readJson(c);
    if (typeof event !== 'string' || !EVENT_NAME.test(event) || !payload || typeof payload !== 'object'
      || !isDiscordId((payload as Record<string, unknown>).guildId)) {
      return c.json({ error: 'Événement illisible.' }, 400);
    }
    const name = event as KotboEventName;
    kotboEventBus.publish(name, payload as KotboEventMap[typeof name]);
    // Une montée de niveau fait aussi relire les succès du membre, comme `levelingService`.
    const { userId } = payload as Record<string, unknown>;
    if (name === 'level:up' && isDiscordId(userId)) refreshAchievementsInBackground(userId);
    return c.body(null, 204);
  });

  // POST /api/internal/members/custom-statuses : { guildId, userIds }
  // Les présences ne sont gardées que dans ce processus. Un membre dont la
  // présence est inconnue est absent de la réponse ; sans statut, il a ''.
  router.post('/api/internal/members/custom-statuses', async (c) => {
    const { guildId, userIds } = await readJson(c);
    if (!isDiscordId(guildId) || !Array.isArray(userIds) || !userIds.every(isDiscordId)) {
      return c.json({ error: 'Membres illisibles.' }, 400);
    }
    const presences = client.guilds.cache.get(guildId)?.presences.cache;
    const statuses: Record<string, string> = {};
    for (const userId of userIds) {
      const presence = presences?.get(userId);
      if (presence) statuses[userId] = presence.activities.find((a) => a.type === ActivityType.Custom)?.state ?? '';
    }
    return c.json({ statuses });
  });

  // POST /api/internal/voice/announce : { guildId, userId, kind, label }
  // Le bot Rust va déplacer ou déconnecter ce membre : le journal vocal, écrit
  // ici, nomme l'auteur. L'identifiant rendu sert à retirer l'annonce.
  router.post('/api/internal/voice/announce', async (c) => {
    const { guildId, userId, kind, label } = await readJson(c);
    if (!isDiscordId(guildId) || !isDiscordId(userId) || typeof label !== 'string' || (kind !== 'move' && kind !== 'disconnect')) {
      return c.json({ error: 'Annonce illisible.' }, 400);
    }
    const id = randomUUID();
    voiceAnnouncements.set(id, annoncerIntentionVocale(guildId, userId, kind, { libelle: label }));
    setTimeout(() => voiceAnnouncements.delete(id), 10_000).unref();
    return c.json({ id });
  });

  // POST /api/internal/voice/take-back : { id } — l'appel à Discord a échoué.
  router.post('/api/internal/voice/take-back', async (c) => {
    const { id } = await readJson(c);
    if (typeof id === 'string') {
      voiceAnnouncements.get(id)?.();
      voiceAnnouncements.delete(id);
    }
    return c.body(null, 204);
  });

  // POST /api/internal/voice/take : { guildId, userId, kind }
  // Le journal vocal est écrit par le bot Rust : il demande qui a voulu ce
  // déplacement. L'annonce est consommée ; `null` si aucun bot n'en est l'auteur.
  router.post('/api/internal/voice/take', async (c) => {
    const { guildId, userId, kind } = await readJson(c);
    if (!isDiscordId(guildId) || !isDiscordId(userId) || (kind !== 'move' && kind !== 'disconnect')) {
      return c.json({ error: 'Déplacement illisible.' }, 400);
    }
    return c.json({ label: prendreIntentionVocale(guildId, userId, kind)?.libelle ?? null });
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
