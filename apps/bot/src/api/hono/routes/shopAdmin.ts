import { OpenAPIHono } from '@hono/zod-openapi';
import type { Context } from 'hono';
import { type Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import {
  decideShopOrder,
  ShopError,
} from '../../../services/shop/shopService.js';
import { requireAuth } from '../middleware/auth.js';
import { resolveDashboardAccess, resolveMemberFeatureAccess } from '../../shared.js';
import { recordAdminAudit } from '../../../services/system/adminAuditService.js';

// ============================================================================
// BOUTIQUE DU SERVEUR (`/boutique` sur Discord)
//
// Offres, codes promo, commandes à valider et réglages, depuis la page
// Économie du dashboard. Droits : gérer le serveur, ou « configurer » la
// section Économie. Les écritures d'un admin global Kotbo sont journalisées.
// ============================================================================

const SNOWFLAKE = /^\d{17,20}$/;
const CUID = /^[a-z0-9]{20,32}$/;
const READ_METHODS = new Set(['GET', 'HEAD', 'OPTIONS']);

function fail(c: Context, err: unknown) {
  if (err instanceof ShopError) return c.json({ error: err.code, detail: null }, err.status as 400);
  logger.error('ShopAdmin', 'Erreur non gérée :', err);
  return c.json({ error: 'internal' }, 500);
}

async function body(c: Context): Promise<Record<string, unknown>> {
  try {
    const value = await c.req.json();
    return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

export function createShopAdminRouter(client: Client): OpenAPIHono {
  const app = new OpenAPIHono();

  app.use('/api/shop-admin/:guildId', requireAuth);
  app.use('/api/shop-admin/:guildId/*', requireAuth);
  const gate = async (c: Context, next: () => Promise<void>) => {
    const guildId = c.req.param('guildId') ?? '';
    if (!SNOWFLAKE.test(guildId)) return c.json({ error: 'invalid_guild' }, 400);
    const userId = c.var.auth.userId;
    const access = await resolveDashboardAccess(client, guildId, userId);
    if (!access.canViewDashboard) return c.json({ error: 'forbidden' }, 403);
    const features = access.canManageSettings ? {} : await resolveMemberFeatureAccess(client, guildId, access, userId);
    if (!access.canManageSettings && !features.economy?.canConfigure) return c.json({ error: 'forbidden' }, 403);
    if (access.viaGlobalAdmin && !READ_METHODS.has(c.req.method)) {
      void recordAdminAudit({
        actorId: userId,
        actorName: c.var.auth.username ?? null,
        action: 'dashboard.global_admin_write',
        targetType: 'guild',
        targetId: guildId,
        summary: `${c.req.method} ${c.req.path} sur ${client.guilds.cache.get(guildId)?.name ?? guildId}`,
        metadata: { method: c.req.method, route: c.req.path },
      });
    }
    await next();
  };
  app.use('/api/shop-admin/:guildId', gate);
  app.use('/api/shop-admin/:guildId/*', gate);

  app.post('/api/shop-admin/:guildId/orders/:orderId/decide', async (c) => {
    const orderId = c.req.param('orderId');
    if (!CUID.test(orderId)) return c.json({ error: 'order_missing' }, 404);
    const input = await body(c);
    try {
      const order = await decideShopOrder(client, c.req.param('guildId'), orderId, c.var.auth.userId, input.approve === true, input.reason);
      return c.json({ ok: true, status: order.status });
    } catch (err) {
      return fail(c, err);
    }
  });

  return app;
}
