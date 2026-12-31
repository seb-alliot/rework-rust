import type { WelcomeMenuPage, WelcomeThreadConfig, WelcomeThreadStep } from '@prisma/client';
import prisma from '../../utils/db.js';

/** Bornes de l'intervalle entre deux messages scénarisés */
const MIN_STEP_DELAY_MS = 250;
const MAX_STEP_DELAY_MS = 120_000;
/** Limites Discord sur les composants */
export const MAX_MENU_PAGES = 25;
export const MAX_THREAD_STEPS = 20;
// Type écrit à la main plutôt que Prisma.WelcomeThreadConfigGetPayload<{ include: ... }> :
// ce générique force tsc à réexpanser tout le graphe de relations du schéma (143 modèles)
// à chaque usage, ce qui provoque des OOM du typechecker sur ce projet.
export type WelcomeThreadConfigWithRelations = WelcomeThreadConfig & {
  steps: WelcomeThreadStep[];
  pages: WelcomeMenuPage[];
};

/**
 * Récupère ou initialise la configuration du thread d'accueil d'une guilde
 */
export async function getOrCreateWelcomeThreadConfig(guildId: string): Promise<WelcomeThreadConfigWithRelations> {
  const include = {
    steps: { orderBy: { order: 'asc' as const } },
    pages: { orderBy: { order: 'asc' as const } },
  };

  const existing = await prisma.welcomeThreadConfig.findUnique({ where: { guildId }, include });
  if (existing) return existing;

  return prisma.welcomeThreadConfig.create({ data: { guildId }, include });
}

export function clampStepDelay(delayMs: number): number {
  if (!Number.isFinite(delayMs)) return MIN_STEP_DELAY_MS;
  return Math.min(Math.max(Math.round(delayMs), MIN_STEP_DELAY_MS), MAX_STEP_DELAY_MS);
}

/** Menus de rôles du serveur, à joindre à un message du fil. */
export async function listAttachableRoleMenus(guildId: string): Promise<Array<{ id: string; title: string }>> {
  return prisma.reactionRoleMenu.findMany({
    where: { guildId },
    select: { id: true, title: true },
    orderBy: { createdAt: 'desc' },
  });
}
