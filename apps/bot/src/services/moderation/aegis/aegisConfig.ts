/**
 * Configuration Kotbo × AegisAI d'un serveur : lecture en cache (chaque
 * message la consulte) et validation des modifications venues du dashboard.
 */
import type { AegisConfig } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { cache } from '../../../utils/cache.js';
import { getGuildPlan } from '../../system/planService.js';

/** Ce que le traitement lit : sans dates, la valeur fait l'aller-retour Redis telle quelle. */
export type AegisRuntimeConfig = Omit<AegisConfig, 'createdAt' | 'updatedAt' | 'trainingConsentAt' | 'trainingConsentById' | 'trainingSync' | 'analyzedUntil' | 'historySync'> & {
  /** Plan Gratuit : une décision « auto » part en revue, le bot n'agit jamais seul. */
  reviewOnly?: boolean;
};

const configKey = (guildId: string) => `guild:${guildId}:aegis-config`;
const CONFIG_TTL_SECONDS = 300;

async function readAegisConfig(guildId: string): Promise<AegisRuntimeConfig | null> {
  const value = await cache.wrap<AegisRuntimeConfig | { enabled: false }>(configKey(guildId), CONFIG_TTL_SECONDS, async () => {
    const row = await prisma.aegisConfig.findUnique({ where: { guildId } });
    if (!row) return { enabled: false };
    const { createdAt: _c, updatedAt: _u, trainingConsentAt: _a, trainingConsentById: _b, trainingSync: _s, analyzedUntil: _n, historySync: _h, ...runtime } = row;
    return runtime;
  });
  return 'guildId' in value ? value : null;
}

/**
 * AegisAI en gratuit : revue seule. Il note les messages et envoie les plus
 * toxiques au staff, sans action automatique ni modules dérivés (conflits,
 * harcèlement, détresse) ni analyse étendue (fils, vocaux, pseudos, tickets).
 */
export function freeTierAegisConfig(config: AegisRuntimeConfig): AegisRuntimeConfig {
  return {
    ...config,
    reviewOnly: true,
    conflictEnabled: false,
    harassmentEnabled: false,
    distressEnabled: false,
    analyzeThreads: false,
    analyzeVoiceChats: false,
    analyzeNicknames: false,
    analyzeTickets: false,
    ticketPriorityBoost: false,
  };
}

async function readPlanAwareConfig(guildId: string): Promise<AegisRuntimeConfig | null> {
  const config = await readAegisConfig(guildId);
  if (!config) return config;
  return (await getGuildPlan(guildId)) === 'FREE' ? freeTierAegisConfig(config) : config;
}

/** Configuration active, ou null si le module est éteint sur ce serveur. */
export async function getAegisConfig(guildId: string): Promise<AegisRuntimeConfig | null> {
  const config = await readPlanAwareConfig(guildId);
  return config?.enabled ? config : null;
}

/**
 * Configuration des messages à envoyer : module allumé, ou éteint mais
 * partage pour l'entraînement accepté (le message part alors sans rien
 * déclencher). null : rien ne part.
 */
export async function getAegisSendConfig(guildId: string): Promise<AegisRuntimeConfig | null> {
  const config = await readPlanAwareConfig(guildId);
  return config && (config.enabled || config.trainingConsent === true) ? config : null;
}

export async function invalidateAegisConfig(guildId: string): Promise<void> {
  await cache.delete(configKey(guildId));
}
