import { OpenAPIHono } from '@hono/zod-openapi';
import type { Context } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { requireAuth } from '../middleware/auth.js';
import { resolveAdminAccess } from '../../shared.js';

// ============================================================================
// SITES COMMUNAUTAIRES : ADMINISTRATION KOTBO
//
// Réservé aux admins globaux. Les signalements « Signaler ce site » arrivent
// ici, pas chez les gérants du serveur. Suspendre un site le met hors ligne
// (451) et l'empêche d'être republié tant que la suspension n'est pas levée.
// Chaque décision est journalisée.
// ============================================================================

export function createAdminSitesRouter(client: Client): OpenAPIHono {
  const app = new OpenAPIHono();
  app.use('/api/admin/sites', requireAuth);
  app.use('/api/admin/sites/*', requireAuth);
  const gate = async (c: Context, next: () => Promise<void>) => {
    if (!(await resolveAdminAccess(client, c.var.auth.userId))) return c.json({ error: 'forbidden' }, 403);
    await next();
  };
  app.use('/api/admin/sites', gate);
  app.use('/api/admin/sites/*', gate);

  app.get('/api/admin/sites', async (c) => {
    const query = (c.req.query('q') ?? '').trim().toLowerCase().slice(0, 60);
    const sites = await prisma.communitySite.findMany({
      where: query ? { OR: [{ slug: { contains: query } }, { guildId: query }, { name: { contains: query, mode: 'insensitive' } }] } : {},
      orderBy: { updatedAt: 'desc' },
      take: 100,
      select: {
        id: true,
        guildId: true,
        slug: true,
        name: true,
        published: true,
        suspendedAt: true,
        suspendedReason: true,
        updatedAt: true,
        _count: { select: { pages: true, reports: { where: { status: 'OPEN' } } } },
      },
    });
    return c.json({
      sites: sites.map((s) => ({ ...s, guildName: client.guilds.cache.get(s.guildId)?.name ?? null })),
    });
  });

  return app;
}
