import { isModulePaused } from '@kotbo/contracts';
import { hasBlockingIssue, pausedModuleIssues, validateGraph, getNodeDef, type WorkflowGraph } from '@kotbo/shared';
import prisma from '../../../utils/db.js';
import { cache } from '../../../utils/cache.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

/**
 * Orchestration des workflows : déclenchement depuis le bus d'événements,
 * persistance des exécutions et reprise de celles suspendues par un « Attendre ».
 */

/**
 * Court volontairement : l'invalidation explicite ne touche que le cache
 * mémoire du processus qui écrit. En mode distribué (`EVENTBUS_DISTRIBUTED`),
 * le processus qui traite les événements garde sa copie jusqu'à expiration, et
 * cette borne fixe le délai maximal avant qu'un workflow fraîchement activé
 * ne parte.
 */
const TRIGGER_EVENTS_TTL_SECONDS = 60;

/** Préfixe `guild:` : `cache.invalidateGuild` balaie la clé avec le reste. */
function triggerEventsKey(guildId: string): string {
  return `guild:${guildId}:workflow-trigger-events`;
}

async function invalidateTriggerEvents(guildId: string): Promise<void> {
  await cache.delete(triggerEventsKey(guildId)).catch(() => null);
}

/**
 * Événements pour lesquels le serveur a au moins un workflow actif.
 *
 * `dispatchEvent` est appelée à chaque message, chaque réaction et chaque
 * arrivée : sans cette liste, un serveur sans le moindre workflow paierait une
 * requête SQL par message. La liste tient dans le cache mémoire de premier
 * niveau, et toute écriture sur un workflow la périme.
 */
export async function activeTriggerEvents(guildId: string): Promise<string[]> {
  const key = triggerEventsKey(guildId);

  const cached = await cache.get<string[]>(key);
  if (cached) return cached;

  const rows = await prisma.workflow.findMany({
    where: { guildId, enabled: true },
    select: { triggerEvent: true },
    distinct: ['triggerEvent'],
  });

  const events = rows.map((row) => row.triggerEvent);
  await cache.set(key, events, TRIGGER_EVENTS_TTL_SECONDS);
  return events;
}

// ============================================================================
// ENREGISTREMENT
// ============================================================================

export interface SaveWorkflowInput {
  name: string;
  description?: string | null;
  enabled?: boolean;
  graph: WorkflowGraph;
}

export class WorkflowValidationError extends UserFacingError {
  constructor(public readonly issues: { code: string; message: string }[]) {
    super(issues.map((i) => i.message).join(' '));
    this.name = 'WorkflowValidationError';
  }
}

/**
 * Le type et l'événement du déclencheur sont extraits du graphe et stockés à
 * plat : c'est ce qui permet de retrouver en une requête indexée les workflows
 * concernés par un événement, sans désérialiser tous les graphes du serveur.
 */
function extractTrigger(graph: WorkflowGraph): { triggerType: string; triggerEvent: string } {
  const trigger = graph.nodes.find((node) => getNodeDef(node.type)?.category === 'trigger');
  const def = trigger ? getNodeDef(trigger.type) : undefined;
  if (!trigger || !def?.event) {
    throw new WorkflowValidationError([{ code: 'NO_TRIGGER', message: 'Le workflow n\'a aucun déclencheur.' }]);
  }
  return { triggerType: trigger.type, triggerEvent: def.event };
}

function assertValid(graph: WorkflowGraph): void {
  const issues = [...validateGraph(graph), ...pausedModuleIssues(graph, isModulePaused)];
  if (hasBlockingIssue(issues)) {
    throw new WorkflowValidationError(issues.filter((i) => i.severity === 'error'));
  }
}

export async function createWorkflow(guildId: string, input: SaveWorkflowInput, createdById: string) {
  assertValid(input.graph);
  const { triggerType, triggerEvent } = extractTrigger(input.graph);

  const workflow = await prisma.workflow.create({
    data: {
      guildId,
      name: input.name.trim().slice(0, 100) || 'Workflow',
      description: input.description?.slice(0, 500) ?? null,
      enabled: input.enabled ?? false,
      triggerType,
      triggerEvent,
      graph: input.graph as never,
      createdById,
    },
  });

  await invalidateTriggerEvents(guildId);
  return workflow;
}

export async function updateWorkflow(guildId: string, id: string, input: SaveWorkflowInput) {
  assertValid(input.graph);
  const { triggerType, triggerEvent } = extractTrigger(input.graph);

  const { count } = await prisma.workflow.updateMany({
    where: { id, guildId },
    data: {
      name: input.name.trim().slice(0, 100) || 'Workflow',
      description: input.description?.slice(0, 500) ?? null,
      enabled: input.enabled ?? false,
      triggerType,
      triggerEvent,
      graph: input.graph as never,
    },
  });

  if (count === 0) return null;

  if (!input.enabled) await forgetSweep(id);
  await invalidateTriggerEvents(guildId);
  return prisma.workflow.findUnique({ where: { id } });
}

/**
 * Oublie où en était le balayage d'ancienneté ou d'inactivité.
 *
 * Appelé à la désactivation : réactivée des mois plus tard, l'automatisation
 * lancerait sinon d'un coup tous les membres passés par le seuil entre-temps.
 * Elle repart comme à sa première activation.
 */
async function forgetSweep(workflowId: string): Promise<void> {
  await prisma.workflowSweep.deleteMany({ where: { workflowId } });
}

// ── Essai à blanc ─────────────────────────────────────────────────────────────

export async function deleteWorkflow(guildId: string, id: string): Promise<boolean> {
  const { count } = await prisma.workflow.deleteMany({ where: { id, guildId } });
  if (count > 0) await invalidateTriggerEvents(guildId);
  return count > 0;
}

/**
 * Bascule l'état d'un workflow. Passe par le service plutôt que par une écriture
 * directe depuis la route : c'est ce qui garantit que la liste des événements
 * actifs est périmée en même temps.
 */
export async function setWorkflowEnabled(guildId: string, id: string, enabled: boolean): Promise<boolean> {
  const { count } = await prisma.workflow.updateMany({ where: { id, guildId }, data: { enabled } });
  if (count > 0 && !enabled) await forgetSweep(id);
  if (count > 0) await invalidateTriggerEvents(guildId);
  return count > 0;
}

export async function listWorkflows(guildId: string) {
  return prisma.workflow.findMany({
    where: { guildId },
    orderBy: { updatedAt: 'desc' },
    select: {
      id: true, name: true, description: true, enabled: true,
      triggerType: true, triggerEvent: true,
      runCount: true, successCount: true, failureCount: true,
      lastRunAt: true, lastError: true, updatedAt: true,
    },
  });
}

export async function getWorkflow(guildId: string, id: string) {
  return prisma.workflow.findFirst({ where: { id, guildId } });
}

// ============================================================================
// PURGE DU JOURNAL
// ============================================================================

/**
 * Durée de conservation du journal. Une exécution porte le payload de son
 * déclencheur, donc le contenu des messages, y compris supprimés : le garder
 * indéfiniment n'est ni tenable en volume ni défendable pour les membres.
 */
export const WORKFLOW_EXECUTION_RETENTION_DAYS = 30;
const EXECUTION_STATUSES = ['RUNNING', 'WAITING', 'COMPLETED', 'FAILED', 'CANCELLED'] as const;
export type ExecutionStatus = (typeof EXECUTION_STATUSES)[number];

/**
 * Journal des exécutions, des plus récentes aux plus anciennes.
 *
 * `before` pagine sur la date de départ : la page suivante reprend strictement
 * avant la dernière exécution reçue. `failedStep` nomme le nœud qui a échoué,
 * pour qu'un échec se comprenne sans ouvrir le rejeu.
 */
export async function listExecutions(
  guildId: string,
  workflowId?: string,
  take = 25,
  options: { status?: ExecutionStatus; before?: Date } = {},
) {
  const executions = await prisma.workflowExecution.findMany({
    where: {
      guildId,
      ...(workflowId ? { workflowId } : {}),
      ...(options.status ? { status: options.status } : {}),
      ...(options.before ? { startedAt: { lt: options.before } } : {}),
    },
    orderBy: { startedAt: 'desc' },
    take: Math.min(100, Math.max(1, take)),
    select: {
      id: true, workflowId: true, status: true, error: true,
      nodeVisits: true, iterations: true, resumeAt: true,
      startedAt: true, completedAt: true,
      steps: { where: { status: 'ERROR' }, orderBy: { order: 'desc' }, take: 1, select: { nodeType: true } },
    },
  });

  return executions.map(({ steps, ...execution }) => ({
    ...execution,
    failedStep: steps[0]?.nodeType ?? null,
  }));
}

export async function getExecutionDetail(guildId: string, executionId: string) {
  return prisma.workflowExecution.findFirst({
    where: { id: executionId, guildId },
    include: { steps: { orderBy: { order: 'asc' } } },
  });
}
