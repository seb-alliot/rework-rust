/**
 * Avertissement d'enregistrement avant la création d'un ticket.
 *
 * Le membre qui ouvre un ticket lit d'abord, dans une réponse que lui seul
 * voit, que l'échange sera conservé, transcrit à la fermeture et archivé, à
 * des fins de formation et de qualité de service. Le ticket n'est créé
 * qu'après le délai de lecture : l'information précède l'échange au lieu de
 * l'accompagner.
 */

// ── Une seule ouverture à la fois par membre ────────────
//
// Pendant le délai de lecture, un second clic sur le panneau relancerait une
// création en parallèle : les contrôles « ticket déjà ouvert » ne voient rien
// tant que le premier n'est pas écrit en base.

const pending = new Set<string>();

export function beginTicketOpening(guildId: string, userId: string): boolean {
  const key = `${guildId}:${userId}`;
  if (pending.has(key)) return false;
  pending.add(key);
  return true;
}

export function endTicketOpening(guildId: string, userId: string): void {
  pending.delete(`${guildId}:${userId}`);
}
