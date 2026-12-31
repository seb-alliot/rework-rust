import prisma from '../../utils/db.js';
import { Prisma } from '@prisma/client';
import { assertFreeQuota } from '../system/freeQuota.js';

// ============================================================================
// TYPES
// ============================================================================

export type CustomFormField = {
  id: string;
  type: 'short_text' | 'paragraph' | 'multiple_choice' | 'checkboxes' | 'dropdown' | 'email' | 'number' | 'date' | 'discord_connect';
  label: string;
  description?: string;
  required: boolean;
  options?: string[];
};

export type CustomFormStructure = {
  title: string;
  description?: string;
  fields: CustomFormField[];
};

// ============================================================================
// CRUD FORMULAIRES
// ============================================================================

/** Recrutements du serveur : formulaires marqués recrutement + anciens formulaires dédiés. */
async function countRecruitmentForms(guildId: string): Promise<number> {
  const [custom, legacy] = await Promise.all([
    prisma.customForm.count({ where: { guildId, isRecruitment: true } }),
    prisma.recruitmentForm.count({ where: { guildId } }),
  ]);
  return custom + legacy;
}

/** Refuse un formulaire de plus quand le serveur a atteint le plafond de l'offre gratuite. */
async function assertFormQuota(guildId: string, isRecruitment: boolean): Promise<void> {
  if (isRecruitment) {
    await assertFreeQuota(guildId, 'recruitmentForms', () => countRecruitmentForms(guildId));
    return;
  }
  await assertFreeQuota(guildId, 'customForms', async () => {
    // Le formulaire d'appel par défaut est posé par Kotbo : il ne compte pas.
    const appeal = await prisma.banAppealConfig.findUnique({ where: { guildId }, select: { formId: true } });
    return prisma.customForm.count({
      where: { guildId, isRecruitment: false, ...(appeal?.formId ? { id: { not: appeal.formId } } : {}) },
    });
  });
}

export async function createCustomForm(
  guildId: string,
  data: {
    name: string;
    description?: string;
    structure: CustomFormStructure;
    isRecruitment?: boolean;
    requiresDiscordAuth?: boolean;
    theme?: object | null;
    customCss?: string | null;
    hierarchyId?: string | null;
  }
) {
  await assertFormQuota(guildId, data.isRecruitment ?? false);
  return prisma.customForm.create({
    data: {
      guildId,
      name: data.name,
      description: data.description,
      structure: data.structure as unknown as Prisma.InputJsonValue,
      isActive: true,
      isRecruitment: data.isRecruitment ?? false,
      requiresDiscordAuth: data.requiresDiscordAuth ?? false,
      theme: data.theme ? (data.theme as Prisma.InputJsonValue) : undefined,
      customCss: data.customCss ?? undefined,
      hierarchyId: data.hierarchyId ?? undefined,
    },
  });
}

export async function deleteCustomForm(formId: string, guildId: string) {
  // Détacher les événements liés avant de supprimer
  await prisma.event.updateMany({
    where: { formId, guildId },
    data: { formId: null },
  });

  return prisma.customForm.deleteMany({
    where: { id: formId, guildId },
  });
}
