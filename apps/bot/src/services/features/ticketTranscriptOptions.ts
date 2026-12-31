import type { Prisma, Ticket } from '@prisma/client';

/**
 * Réglages de transcription d'un ticket : jusqu'où elle remonte, quelles
 * périodes elle écarte et qui la reçoit en MP. Partagé par les quatre surfaces
 * (bouton, commande, dashboard, archivage) pour qu'elles ne divergent pas.
 */

type ClosedSpan = { from: string; to: string };

function readSpans(value: unknown): ClosedSpan[] {
  if (!Array.isArray(value)) return [];
  return value.filter((s): s is ClosedSpan => !!s && typeof s.from === 'string' && typeof s.to === 'string');
}

/**
 * Valeur de `closedSpans` à écrire à la réouverture : la période qui s'achève
 * (de la fermeture à maintenant) rejoint les précédentes.
 */
export function withClosedSpan(ticket: Pick<Ticket, 'closedAt' | 'closedSpans'>): Prisma.InputJsonValue {
  const spans = readSpans(ticket.closedSpans);
  if (!ticket.closedAt) return spans;
  return [...spans, { from: ticket.closedAt.toISOString(), to: new Date().toISOString() }];
}
