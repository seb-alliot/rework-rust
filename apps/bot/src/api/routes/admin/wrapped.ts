/**
 * Console admin du Wrapped (`/api/admin/wrapped/*`) : tests sur la beta. L'accès administrateur bot est vérifié
 * en amont par `handleAdminRoutes` ; chaque écriture est journalisée comme les autres actions admin.
 *
 *   POST   /api/admin/wrapped/generate             génère maintenant, même figé, avec `asOf` optionnel
 */
import type { Client } from 'discord.js';
import type { Context } from 'hono';
import type {
  WrappedAdminSnapshotResponse,
  WrappedGenerateBody,
  WrappedKind,
} from '@kotbo/contracts';
import type { AuthClaims } from '../../shared.js';
import { fail, readBody, requestIp, send } from '../../hono/dashboard/kit.js';
import { recordAdminAudit } from '../../../services/system/adminAuditService.js';
import { WrappedError } from '../../../services/wrapped/wrappedContext.js';
import {
  generationState,
  getOrComputeRow,
} from '../../../services/wrapped/wrappedService.js';

const DISCORD_ID = /^\d{17,20}$/;
const KINDS: readonly WrappedKind[] = ['member', 'server', 'global', 'staff'];

const isKind = (value: unknown): value is WrappedKind => typeof value === 'string' && (KINDS as readonly string[]).includes(value);

function failure(c: Context, err: unknown, fallback: string): Response {
  return err instanceof WrappedError ? send(c, { error: err.message }, err.status) : fail(c, err, fallback, 'AdminAPI');
}

/** Valide la cible d'un snapshot : les identifiants requis par son type, et rien d'autre. */
function target(kind: unknown, guildId: unknown, userId: unknown) {
  if (!isKind(kind)) throw new WrappedError(400, 'Type de Wrapped invalide.');
  const g = typeof guildId === 'string' ? guildId : '';
  const u = typeof userId === 'string' ? userId : '';
  if (kind !== 'global' && !DISCORD_ID.test(g)) throw new WrappedError(400, 'Identifiant de serveur invalide.');
  if ((kind === 'member' || kind === 'global') && !DISCORD_ID.test(u)) throw new WrappedError(400, 'Identifiant de membre invalide.');
  return { kind, guildId: kind === 'global' ? null : g, userId: kind === 'member' || kind === 'global' ? u : null };
}

export async function handleAdminWrappedRoutes(
  c: Context,
  parts: string[],
  client: Client,
  user: AuthClaims,
): Promise<Response | null> {
  const method = c.req.method;
  const url = new URL(c.req.url);
  const audit = (action: string, summary: string, targetId: string | null, metadata?: Record<string, string | number | null>) =>
    recordAdminAudit({ actorId: user.userId, actorName: user.username, action, targetType: 'guild', targetId, summary, metadata, ip: requestIp(c) });

  if (parts[3] === 'generate' && parts.length === 4 && method === 'POST') {
    try {
      const body = await readBody<Partial<WrappedGenerateBody>>(c);
      const { kind, guildId, userId } = target(body?.kind, body?.guildId, body?.userId);
      let asOf: Date | undefined;
      if (body?.asOf !== undefined) {
        asOf = new Date(body.asOf);
        if (Number.isNaN(asOf.getTime())) throw new WrappedError(400, 'Date asOf invalide.');
      }
      const row = await getOrComputeRow(client, kind, guildId, userId, { force: true, asOf });
      await audit('wrapped.generate', `Wrapped ${kind} généré${asOf ? ` (asOf ${asOf.toISOString().slice(0, 10)})` : ''}`, guildId, { kind, userId, asOf: asOf?.toISOString() ?? null });
      return send(c, { state: generationState(row), snapshot: row.data } satisfies WrappedAdminSnapshotResponse);
    } catch (err) {
      return failure(c, err, 'Impossible de générer le Wrapped.');
    }
  }

  return null;
}
