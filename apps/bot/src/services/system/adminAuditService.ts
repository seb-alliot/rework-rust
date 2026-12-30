/**
 * Journal des actions sensibles de la console admin globale.
 *
 * Les endpoints `/api/admin/*` agissent sur l'ensemble des serveurs (depart
 * force, redemarrage de shard, broadcast, blacklist...). Sans trace horodatee
 * nommant l'auteur, une action destructrice est indistinguable d'un bug.
 */
import type { Prisma } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

export type AdminAuditOutcome = 'OK' | 'FAILED';

export interface AdminAuditEntry {
  actorId: string;
  actorName?: string | null;
  /** Identifiant stable en `domaine.action`, ex: `broadcast.send`. */
  action: string;
  targetType?: string | null;
  targetId?: string | null;
  summary: string;
  metadata?: Prisma.InputJsonValue | null;
  outcome?: AdminAuditOutcome;
  ip?: string | null;
}

/**
 * Ecrit une entree d'audit. Volontairement non bloquant : un incident sur la
 * table de journal ne doit jamais empecher l'action d'aboutir ni renvoyer une
 * erreur a l'admin.
 */
export async function recordAdminAudit(entry: AdminAuditEntry): Promise<void> {
  try {
    await prisma.adminAuditLog.create({
      data: {
        actorId: entry.actorId,
        actorName: entry.actorName ?? null,
        action: entry.action,
        targetType: entry.targetType ?? null,
        targetId: entry.targetId ?? null,
        summary: entry.summary.slice(0, 500),
        metadata: entry.metadata ?? undefined,
        outcome: entry.outcome ?? 'OK',
        ip: entry.ip ?? null,
      },
    });
  } catch (err) {
    logger.warn('AdminAudit', `Ecriture du journal impossible (${entry.action}): ${(err as Error).message}`);
  }
}

