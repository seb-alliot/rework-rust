import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../../utils/logger.js';
import { auditUserOf, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import { getGuildName, pushAudit } from '../../../shared.js';
import {
  createTask,
} from '../../../../services/staff/staffLeadershipService.js';
import { publicErrorMessage } from '../../../../utils/publicError.js';

export function createTasksRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.post(`${base}/tasks`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    const auditUser = auditUserOf(c);
    try {
      const body = await readBody<{
        title: string;
        description?: string | null;
        priority: 'LOW' | 'MEDIUM' | 'HIGH';
        dueDate?: string | null;
        assigneeId: string;
      }>(c);

      if (!body?.title || !body?.assigneeId) {
        return send(c, { error: 'title et assigneeId sont obligatoires' }, 400);
      }

      const dueDate = body.dueDate ? new Date(body.dueDate) : null;
      const task = await createTask(
        guildId,
        user.userId,
        body.title,
        body.description || null,
        body.priority || 'MEDIUM',
        dueDate,
        body.assigneeId
      );

      await pushAudit(guildId, {
        user: auditUser,
        action: 'Création tâche',
        context: getGuildName(client, guildId),
        module: 'Staff Management',
        eventType: 'Manuel',
        details: `Tâche "${body.title}" créée pour ${body.assigneeId}`,
        channelId: null,
      });

      return send(c, { task }, 201);
    } catch (err: unknown) {
      logger.error('StaffAPI', 'Error creating task:', err);
      return send(c, { error: publicErrorMessage(err, 'Erreur lors de la création de la tâche') }, 500);
    }
  });

  return router;
}

