/**
 * Contexte et helpers partages par les sous-routeurs de `modules/`.
 *
 * Extraits de modules.ts, ou ils precedaient une fonction de ~5900 lignes.
 */
import { tellRustBot } from '../../../../services/core/askRustBot.js';
import { isOwnedByRust } from '../../../../services/core/rustOwnership.js';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { type CommandAccessLevel, type DashboardPresetKey, type SeverityLevel } from '../../../shared.js';

export const PRESET_COMMAND_OVERRIDES: Record<DashboardPresetKey, Partial<Record<string, CommandAccessLevel>>> = {
  general: {},
  gaming: {},
  dev: {},
};

export const _DEFAULT_SEVERITY_BY_MODULE = [
  { module: 'auth', level: 'info' as SeverityLevel },
  { module: 'moderation', level: 'attention' as SeverityLevel },
  { module: 'tickets', level: 'info' as SeverityLevel },
  { module: 'system', level: 'critique' as SeverityLevel }
];

export const _DEFAULT_MESSAGE_TEMPLATE = 'Bonjour {user}, ...';

// Le builder canonique (et type) vit dans shared/core.ts. En garder une copie
// ici avait fini par produire une forme de regle que
// `normalizeCommandRestrictions` ne relisait pas.
export { buildCommandRestrictionsForPreset } from '../../../shared.js';

/**
 * Bascule des statistiques de mots, ecrite depuis deux pages : le panneau
 * « Analytique avancee » l'allume d'un clic, l'onglet Verification de la page
 * Comptes multiples la coche avec le reste de ses reglages. Les deux routes
 * passent par ici pour que l'activation garde son effet de bord : reprendre les
 * messages deja journalises, sans quoi la page reste vide le temps que le suivi
 * en direct accumule.
 */
export async function readWordStatsEnabled(guildId: string): Promise<boolean> {
  const guild = await prisma.guild.findUnique({
    where: { id: guildId },
    select: { wordStatsEnabled: true },
  });
  return guild?.wordStatsEnabled ?? false;
}

export function startWordStatsBackfillIfTurnedOn(
  guildId: string,
  wasEnabled: boolean | null,
  isEnabled: unknown,
  source: string,
): void {
  if (wasEnabled !== false || isEnabled !== true) return;
  if (isOwnedByRust('analytics')) return tellRustBot('analytics', 'word_stats_turned_on', guildId);
  void (async () => {
    const { startWordStatsBackfill, backfillMessageMentions } = await import('../../../../services/analytics/wordStatsBackfillService.js');
    await backfillMessageMentions(guildId).catch((err) =>
      logger.error(source, `Backfill des mentions échoué pour ${guildId}:`, err),
    );
    await startWordStatsBackfill(guildId);
  })().catch((err) =>
    logger.error(source, `Lancement du backfill des stats de mots échoué pour ${guildId}:`, err),
  );
}
