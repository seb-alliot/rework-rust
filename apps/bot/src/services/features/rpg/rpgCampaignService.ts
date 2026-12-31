/**
 * Avancement dans la campagne.
 *
 * Le service branche le récit sur des compteurs qui existent déjà : `trackCampaign` reçoit
 * les mêmes objectifs que les quêtes, depuis le même entonnoir. Aucun nouveau point de
 * comptage n'est ajouté au jeu, ce qui évite qu'une étape avance dans un écran et pas
 * dans l'autre.
 */

import type { Prisma } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import {
  getChapter,
  getStep,
  isCounterObjective,
  nextChapter,
  scaleCampaignChapter,
  totalSteps,
  type CampaignChapter,
  type CampaignReward,
  type CampaignScale,
  type CampaignStep,
} from './rpgCampaign.js';
import type { RpgQuestObjective } from './rpgQuestPolicy.js';
import { getRpgRules } from '../economyService.js';

/** Campagne ouverte ou non sur le serveur, et pourcentages appliqués au catalogue. */
async function campaignSettings(guildId: string): Promise<{ enabled: boolean; scale: CampaignScale }> {
  const rules = await getRpgRules(guildId);
  return { enabled: rules.campaignEnabled, scale: { rewardPct: rules.campaignRewardPct, targetPct: rules.campaignTargetPct } };
}

/** Chapitre du catalogue tel que le serveur l'a réglé, `null` s'il n'existe plus. */
function settledChapter(chapterId: string, scale: CampaignScale): CampaignChapter | null {
  const chapter = getChapter(chapterId);
  return chapter ? scaleCampaignChapter(chapter, scale) : null;
}

/**
 * Compteur d'une étape.
 *
 * `REACH_LEVEL` se lit sur le profil plutôt que dans la colonne : incrémenter un compteur
 * à chaque niveau gagné le désynchroniserait du niveau réel dès le premier gain manqué
 * (montée hors ligne, ajustement admin, reset partiel).
 */
function stepCounter(step: CampaignStep, storedCounter: number, level: number): number {
  return isCounterObjective(step.objective) ? storedCounter : level;
}

export type CampaignAdvance = {
  /** Étapes validées par cet appel. Plusieurs d'un coup si un gain en a débloqué plusieurs. */
  completedSteps: { step: CampaignStep; reward: CampaignReward }[];
  /** Chapitres bouclés par cet appel, avec leur récompense de fin. */
  completedChapters: { chapter: CampaignChapter; reward: CampaignReward }[];
  /** `true` quand cet appel a terminé la campagne entière. */
  finished: boolean;
};

const NO_ADVANCE: CampaignAdvance = { completedSteps: [], completedChapters: [], finished: false };

/** Verse une récompense d'étape ou de chapitre. L'objet est cherché par son nom. */
async function grantReward(guildId: string, userId: string, reward: CampaignReward): Promise<void> {
  const profile = await prisma.rpgProfile.findUnique({
    where: { guildId_userId: { guildId, userId } },
    select: { id: true },
  });
  if (!profile) return;

  const writes: Prisma.PrismaPromise<unknown>[] = [
    prisma.rpgProfile.update({
      where: { id: profile.id },
      data: { balance: { increment: reward.coins }, xp: { increment: reward.xp } },
    }),
  ];

  if (reward.itemName) {
    // L'objet est cherché dans le catalogue du serveur d'abord, puis dans le global : un
    // serveur qui a personnalisé « Potion de Vie » doit remettre la sienne.
    const item = await prisma.rpgItem.findFirst({
      where: { name: reward.itemName, OR: [{ guildId }, { guildId: null }] },
      // Postgres range les NULL en tête d'un tri décroissant : sans `nulls: 'last'`, l'objet
      // global passait devant la version du serveur.
      orderBy: { guildId: { sort: 'desc', nulls: 'last' } },
      select: { id: true },
    });

    if (item) {
      writes.push(prisma.rpgInventoryItem.upsert({
        where: { rpgProfileId_itemId: { rpgProfileId: profile.id, itemId: item.id } },
        create: { rpgProfileId: profile.id, itemId: item.id, quantity: 1 },
        update: { quantity: { increment: 1 } },
      }));
    } else {
      // Un objet retiré du catalogue ne doit pas faire échouer la récompense entière :
      // le joueur garde ses pièces et son XP, et l'incident part au journal.
      logger.warn('RpgCampaign', `Récompense « ${reward.itemName} » introuvable sur ${guildId}.`);
    }
  }

  await prisma.$transaction(writes);
}

/**
 * Fait avancer la campagne, et boucle autant d'étapes que l'état le permet.
 *
 * La boucle est nécessaire : un seul gain peut valider plusieurs étapes d'affilée (un
 * passage de plusieurs niveaux, un lot d'objets ramassés). S'arrêter à la première
 * laisserait le joueur devant une étape déjà satisfaite, sans rien pour la valider.
 */
async function advance(guildId: string, userId: string, scale: CampaignScale): Promise<CampaignAdvance> {
  const result: CampaignAdvance = { completedSteps: [], completedChapters: [], finished: false };

  // Garde-fou : le catalogue borne le nombre d'étapes, la boucle ne peut pas s'emballer
  // même sur des données incohérentes.
  for (let guard = 0; guard <= totalSteps(); guard++) {
    const progress = await prisma.rpgCampaignProgress.findUnique({
      where: { guildId_userId: { guildId, userId } },
    });
    if (!progress || progress.completedAt) return result;

    const chapter = settledChapter(progress.chapterId, scale);
    const step = chapter?.steps[progress.stepIndex];
    if (!chapter || !step) return result;

    const profile = await prisma.rpgProfile.findUnique({
      where: { guildId_userId: { guildId, userId } },
      select: { level: true },
    });

    const value = stepCounter(step, progress.counter, profile?.level ?? 1);
    if (value < step.target) return result;

    const isLastStep = progress.stepIndex + 1 >= chapter.steps.length;
    const following = isLastStep ? nextChapter(chapter.id) : null;
    const campaignOver = isLastStep && following === null;

    // L'avancement est écrit AVANT le versement : si la récompense échoue, le joueur a au
    // moins progressé, là où l'inverse le laisserait encaisser la même étape en boucle.
    const moved = await prisma.rpgCampaignProgress.updateMany({
      where: { id: progress.id, chapterId: progress.chapterId, stepIndex: progress.stepIndex },
      data: isLastStep
        ? {
          chapterId: following?.id ?? progress.chapterId,
          stepIndex: 0,
          counter: 0,
          completedChapters: { push: chapter.id },
          completedAt: campaignOver ? new Date() : null,
        }
        : { stepIndex: progress.stepIndex + 1, counter: 0 },
    });

    // Un autre appel a avancé entre-temps : c'est lui qui versera, on se retire.
    if (moved.count === 0) return result;

    await grantReward(guildId, userId, step.reward);
    result.completedSteps.push({ step, reward: step.reward });

    if (isLastStep) {
      await grantReward(guildId, userId, chapter.reward);
      result.completedChapters.push({ chapter, reward: chapter.reward });
    }

    if (campaignOver) {
      result.finished = true;
      return result;
    }
  }

  return result;
}

/**
 * Enregistre une action de jeu au crédit de la campagne.
 *
 * Reçoit les mêmes objectifs que les quêtes, depuis le même entonnoir : c'est ce qui
 * garantit qu'une étape ne peut pas avancer dans un écran et pas dans l'autre.
 */
export async function trackCampaign(
  guildId: string,
  userId: string,
  objective: RpgQuestObjective,
  amount = 1,
): Promise<CampaignAdvance> {
  if (amount <= 0) return NO_ADVANCE;

  const settings = await campaignSettings(guildId);
  if (!settings.enabled) return NO_ADVANCE;

  const progress = await prisma.rpgCampaignProgress.findUnique({
    where: { guildId_userId: { guildId, userId } },
  });

  // Pas encore de progression : la campagne démarre au premier passage par l'écran, pas
  // au premier monstre tué. Compter avant que le joueur ait vu l'histoire n'aurait aucun
  // sens, et créerait une ligne pour chaque membre qui touche au RPG.
  if (!progress || progress.completedAt) return NO_ADVANCE;

  const step = getStep(progress.chapterId, progress.stepIndex);
  if (!step || step.objective !== objective) return NO_ADVANCE;

  await prisma.rpgCampaignProgress.update({
    where: { id: progress.id },
    data: { counter: { increment: amount } },
  });

  return advance(guildId, userId, settings.scale);
}
