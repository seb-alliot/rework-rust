import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { type WorkflowGraph } from '@kotbo/shared';
import { logger } from '../../../utils/logger.js';
import { resolveMemberFeatureAccess } from '../../shared.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import {
  WorkflowValidationError,
  testWorkflow,
} from '../../../services/features/workflow/workflowService.js';

/** Un graphe reçu par l'API n'a aucune garantie de forme : on le normalise. */
function parseGraph(raw: unknown): WorkflowGraph | null {
  if (!raw || typeof raw !== 'object') return null;
  const candidate = raw as { nodes?: unknown; edges?: unknown };
  if (!Array.isArray(candidate.nodes) || !Array.isArray(candidate.edges)) return null;
  return { nodes: candidate.nodes, edges: candidate.edges } as WorkflowGraph;
}

export function createWorkflowsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/workflows';

  const workflowAccess = createMiddleware(async (c, next) => {
    const method = c.req.method;
    const access = c.var.effectiveAccess;
    // Masquer la section dans la navigation ne suffit pas : sans ce controle,
    // l'URL et l'API continuent de servir les workflows a un staff a qui le role
    // interdit la page.
    const featureAccess = await resolveMemberFeatureAccess(client, c.req.param('guildId')!, access, c.var.dashboardUser.userId);
    if (!featureAccess.workflows?.canView) {
      return send(c, { error: 'Accès refusé. Votre rôle ne donne pas accès aux automatisations.' }, 403);
    }

    // Creer, modifier, activer et supprimer un workflow n'avait aucun controle :
    // tout staff pouvait effacer les automatisations du serveur.
    //
    // La suppression se demande a part, comme sur les reunions : la matrice des
    // acces distingue « Configurer » de « Supprimer », et un role autorise a
    // regler les automatisations n'a pas pour autant celui de les effacer.
    const requiredWorkflowRight = method === 'DELETE'
      ? featureAccess.workflows?.canDelete
      : featureAccess.workflows?.canConfigure;

    if (method !== 'GET' && !access.canManageSettings && !requiredWorkflowRight) {
      return send(c, {
        error: method === 'DELETE'
          ? 'Accès refusé. Votre rôle ne permet pas de supprimer les automatisations.'
          : 'Accès refusé. Votre rôle ne permet pas de modifier les automatisations.',
      }, 403);
    }
    await next();
  });
  const gate = [...guildRoute(client), workflowAccess] as const;

  // ── Essai à blanc (bouton « Tester » de l'éditeur) ──────────────────────
  // Réservé à qui peut configurer, comme toute requête non GET : l'essai lit
  // les membres et les salons du serveur, même s'il n'y écrit rien.
  router.post(`${base}/test`, ...gate, async (c) => {
    try {
      const body = await readBody<{ graph?: unknown; workflowId?: unknown; memberId?: unknown; source?: unknown }>(c);
      const graph = parseGraph(body?.graph);
      if (!graph) return send(c, { error: 'Graphe invalide' }, 400);
      const guild = client.guilds.cache.get(c.req.param('guildId'));
      if (!guild) return send(c, { error: 'Serveur Discord introuvable' }, 404);
      const result = await testWorkflow(guild, {
        graph,
        workflowId: typeof body?.workflowId === 'string' ? body.workflowId : null,
        userId: c.var.dashboardUser.userId,
        memberId: typeof body?.memberId === 'string' && /^\d{17,20}$/.test(body.memberId) ? body.memberId : null,
        source: body?.source === 'last' ? 'last' : 'sample',
      });
      return send(c, { test: result });
    } catch (err) {
      if (err instanceof WorkflowValidationError) return send(c, { error: 'Graphe invalide', issues: err.issues }, 400);
      logger.error('WorkflowAPI', 'Erreur essai:', err);
      return fail(c, err, "Erreur lors de l'essai de l'automatisation", 'WorkflowAPI');
    }
  });

  return router;
}
