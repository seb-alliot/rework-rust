/**
 * Modèles de concours réutilisables.
 *
 * Relancer le même giveaway chaque semaine imposait de ressaisir lot, durée,
 * gagnants et récompenses à l'identique, avec le risque d'un écart d'une fois
 * sur l'autre. Un modèle fige ces valeurs et sert de point de départ à la
 * création, sur Discord comme sur le dashboard.
 */
import { Prisma } from '@prisma/client';
import type { Client } from 'discord.js';
import prisma from '../../utils/db.js';
import { createGiveaway } from './giveawayService.js';
import { normalizeAppearancePatch, type GiveawayAppearance } from './giveawayAppearance.js';
import { normalizeConditions, type GiveawayCondition } from './giveawayConditions.js';

export interface GiveawayTemplate {
  id: string;
  guildId: string;
  name: string;
  prize: string;
  description: string | null;
  winnerCount: number;
  durationMinutes: number;
  channelId: string | null;
  rpgXp: number;
  rpgCoins: number;
  rpgItemId: string | null;
  needValidation: boolean;
  ignoreBonuses: boolean;
  /** `null` = reprendre le filtre du serveur au lancement. */
  conditions: GiveawayCondition[] | null;
  createDiscordEvent: boolean;
  styleOverrides: Partial<GiveawayAppearance>;
  /** Sauvegarde de configuration dont ce modèle est le jumeau. */
  presetId: string | null;
}

type GiveawayTemplateInput = {
  name: string;
  prize: string;
  description?: string | null;
  winnerCount?: number;
  durationMinutes?: number;
  channelId?: string | null;
  rpgXp?: number;
  rpgCoins?: number;
  rpgItemId?: string | null;
  needValidation?: boolean;
  ignoreBonuses?: boolean;
  conditions?: unknown;
  createDiscordEvent?: boolean;
  styleOverrides?: unknown;
  /**
   * Clef absente : le lien en place est conservé. Corriger un modèle depuis la
   * galerie ne doit pas le détacher de sa sauvegarde, et seul l'enregistrement
   * d'une configuration a de bonnes raisons de le poser ou de le retirer.
   */
  presetId?: string | null;
};

/** Bornes reprises de `createGiveaway` : un modèle ne doit pas créer l'invalide. */
const MAX_DURATION_MINUTES = 525_600;

type TemplateRow = {
  id: string;
  guildId: string;
  name: string;
  prize: string;
  description: string | null;
  winnerCount: number;
  durationMinutes: number;
  channelId: string | null;
  rpgXp: number;
  rpgCoins: number;
  rpgItemId: string | null;
  needValidation: boolean;
  ignoreBonuses: boolean;
  conditions: unknown;
  createDiscordEvent: boolean;
  styleOverrides: unknown;
  presetId: string | null;
};

function toTemplate(row: TemplateRow): GiveawayTemplate {
  return {
    id: row.id,
    guildId: row.guildId,
    name: row.name,
    prize: row.prize,
    description: row.description,
    winnerCount: row.winnerCount,
    durationMinutes: row.durationMinutes,
    channelId: row.channelId,
    rpgXp: row.rpgXp,
    rpgCoins: row.rpgCoins,
    rpgItemId: row.rpgItemId,
    needValidation: row.needValidation,
    ignoreBonuses: row.ignoreBonuses,
    conditions: row.conditions == null ? null : normalizeConditions(row.conditions).conditions,
    createDiscordEvent: row.createDiscordEvent,
    styleOverrides: normalizeAppearancePatch(row.styleOverrides),
    presetId: row.presetId,
  };
}

function boundedInt(value: unknown, fallback: number, min: number, max: number): number {
  const parsed = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(parsed)) return fallback;
  return Math.min(Math.max(Math.trunc(parsed), min), max);
}

function optionalText(value: unknown, limit: number): string | null {
  if (typeof value !== 'string') return null;
  const trimmed = value.trim();
  if (!trimmed || trimmed.length > limit) return null;
  return trimmed;
}

/** Absent ou nul : le modèle suit le filtre du serveur. Une liste invalide est refusée, jamais élargie. */
function normalizedTemplateConditions(raw: unknown): Prisma.InputJsonValue | typeof Prisma.JsonNull {
  if (raw == null) return Prisma.JsonNull;
  const { conditions, rejected } = normalizeConditions(raw);
  if (rejected > 0) throw new Error(`${rejected} condition(s) invalide(s) : vérifie les champs de chaque type.`);
  return conditions as unknown as Prisma.InputJsonValue;
}

/** Valide une saisie de modèle, ou explique pourquoi elle est refusée. */
export function normalizeTemplateInput(input: GiveawayTemplateInput) {
  const name = optionalText(input.name, 80);
  if (!name) throw new Error('Le nom du modèle doit contenir entre 1 et 80 caractères.');

  const prize = optionalText(input.prize, 200);
  if (!prize) throw new Error('Le lot doit contenir entre 1 et 200 caractères.');

  const channelId = typeof input.channelId === 'string' && /^\d{17,20}$/.test(input.channelId)
    ? input.channelId
    : null;

  return {
    name,
    prize,
    description: optionalText(input.description, 2_000),
    winnerCount: boundedInt(input.winnerCount, 1, 1, 20),
    durationMinutes: boundedInt(input.durationMinutes, 1_440, 1, MAX_DURATION_MINUTES),
    channelId,
    rpgXp: boundedInt(input.rpgXp, 0, 0, 1_000_000),
    rpgCoins: boundedInt(input.rpgCoins, 0, 0, 1_000_000),
    rpgItemId: optionalText(input.rpgItemId, 100),
    needValidation: input.needValidation === true,
    ignoreBonuses: input.ignoreBonuses === true,
    conditions: normalizedTemplateConditions(input.conditions),
    createDiscordEvent: input.createDiscordEvent === true,
    styleOverrides: normalizeAppearancePatch(input.styleOverrides),
  };
}

export async function listGiveawayTemplates(guildId: string): Promise<GiveawayTemplate[]> {
  const rows = await prisma.giveawayTemplate.findMany({
    where: { guildId },
    orderBy: { name: 'asc' },
  });
  return rows.map((row) => toTemplate(row as unknown as TemplateRow));
}

/** Retrouve un modèle par son nom, saisi sans casse dans la commande Discord. */
export async function findGiveawayTemplateByName(guildId: string, name: string): Promise<GiveawayTemplate | null> {
  const row = await prisma.giveawayTemplate.findFirst({
    where: { guildId, name: { equals: name.trim(), mode: 'insensitive' } },
  });
  return row ? toTemplate(row as unknown as TemplateRow) : null;
}

/**
 * Lance un concours tel que le modèle le décrit, sans retouche : c'est ce que
 * fait une tâche planifiée, qui n'a personne pour compléter la saisie.
 * `channelId` remplace le salon du modèle ; à défaut des deux, rien ne part.
 * `createGiveaway` refait les contrôles (module actif, salon inscriptible, lot).
 */
export async function launchGiveawayTemplate(
  client: Client,
  guildId: string,
  templateId: string,
  channelId: string | null,
): Promise<{ id: string }> {
  const row = await prisma.giveawayTemplate.findFirst({ where: { id: templateId, guildId } });
  if (!row) throw new Error('Modèle de giveaway introuvable sur ce serveur.');
  const template = toTemplate(row as unknown as TemplateRow);

  const targetChannelId = channelId ?? template.channelId;
  if (!targetChannelId) throw new Error(`Le modèle « ${template.name} » n'a pas de salon : choisissez-en un dans la tâche.`);

  return createGiveaway(
    client,
    guildId,
    targetChannelId,
    template.prize,
    template.winnerCount,
    template.durationMinutes,
    template.description ?? undefined,
    template.rpgXp,
    template.rpgCoins,
    template.rpgItemId,
    template.needValidation,
    null,
    template.styleOverrides,
    template.ignoreBonuses,
    template.createDiscordEvent,
    template.conditions ?? undefined,
  );
}
