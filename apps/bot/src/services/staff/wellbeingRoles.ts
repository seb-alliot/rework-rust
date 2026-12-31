/**
 * Rôles Discord de la cellule de suivi et de sa direction. Seul le
 * propriétaire du serveur les distribue (le bot Rust y veille) :
 * les outils de Kotbo refusent d'y toucher.
 */
import prisma from '../../utils/db.js';

export const CELL_ROLE_REFUSAL =
  'Ce rôle donne accès à la cellule de suivi : seul le propriétaire du serveur peut le donner ou le retirer, depuis Discord.';

export async function cellRoleIds(guildId: string): Promise<Set<string>> {
  const config = await prisma.wellbeingConfig.findUnique({
    where: { guildId },
    select: { teamRoleIds: true, directorRoleIds: true },
  });
  return new Set([...(config?.teamRoleIds ?? []), ...(config?.directorRoleIds ?? [])]);
}
