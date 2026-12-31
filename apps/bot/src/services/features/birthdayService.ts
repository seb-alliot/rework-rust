/**
 * Anniversaires des membres : enregistrement par le membre lui-même, oubli à
 * son départ, fête du jour, rappel du staff et calendrier du mois.
 *
 * Personne d'autre que le membre ne peut saisir sa date : ce service ne prend
 * jamais d'autre identifiant que celui de la personne qui agit.
 */

import {
  AttachmentBuilder,
  DiscordAPIError,
  EmbedBuilder,
  RESTJSONErrorCodes,
  type Client,
  type MessageCreateOptions,
} from 'discord.js';
import type { BirthdayConfig } from '@prisma/client';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { resolveGuildTimezone } from '../../utils/timezone.js';
import { resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { isModuleEnabled } from '../core/moduleGate.js';
import { BIRTHDAY_UPCOMING_DAYS, DEFAULT_BIRTHDAY_SETTINGS, type BirthdaySettings } from '@kotbo/shared';
import {
  daysUntilBirthday,
  localDateIn,
  localHourIn,
  monthsToScan,
  type BirthdayDate,
  type CalendarDate,
} from './birthdayCalendar.js';
import { joinMentions, signupsByMonth } from './birthdayAnnouncement.js';
import { celebratedByDay } from './birthdayCalendarGrid.js';
import { renderBirthdayCalendar } from './birthdayCalendarImage.js';
import { getMemberIdentities } from '../moderation/memberIdentityService.js';
import { isAutoGrantableRole } from '../../utils/adminLockPermissions.js';

export const BIRTHDAY_MODULE = 'birthdays';

/** Mois de la courbe des inscriptions. */
const SIGNUP_MONTHS = 6;

const dateKey = (date: CalendarDate) => `${date.year}-${String(date.month).padStart(2, '0')}-${String(date.day).padStart(2, '0')}`;

/** Nom du fichier joint au message du calendrier, cité par l'embed. */
const CALENDAR_FILE = 'anniversaires.png';

function toSettings(row: BirthdayConfig | null): BirthdaySettings {
  if (!row) return { ...DEFAULT_BIRTHDAY_SETTINGS, extraMessages: [] };
  return {
    channelId: row.channelId,
    roleId: row.roleId,
    message: row.message,
    extraMessages: row.extraMessages,
    groupMessage: row.groupMessage,
    announceHour: row.announceHour,
    embedEnabled: row.embedEnabled,
    embedColor: row.embedColor,
    imageUrl: row.imageUrl,
    wishButton: row.wishButton,
    dmEnabled: row.dmEnabled,
    dmMessage: row.dmMessage,
    reminderChannelId: row.reminderChannelId,
    calendarChannelId: row.calendarChannelId,
    giftCoins: row.giftCoins,
    giftXp: row.giftXp,
    giftXpBoost: row.giftXpBoost,
    giftRoleId: row.giftRoleId,
    giftItemId: row.giftItemId,
    memberGifts: row.memberGifts,
  };
}

export async function getBirthdayConfig(guildId: string): Promise<BirthdaySettings> {
  return toSettings(await prisma.birthdayConfig.findUnique({ where: { guildId } }));
}

/** Changer de salon de calendrier fait réécrire le message dans le nouveau. */
async function saveBirthdayConfig(guildId: string, patch: Partial<BirthdaySettings>): Promise<BirthdaySettings> {
  const data = 'calendarChannelId' in patch ? { ...patch, calendarKey: null } : patch;
  const row = await prisma.birthdayConfig.upsert({
    where: { guildId },
    create: { guildId, ...data },
    update: data,
  });
  return toSettings(row);
}

/** Message du calendrier en place, pour l'effacer quand le salon change. */
async function forgetCalendarMessage(client: Client, guildId: string): Promise<void> {
  const row = await prisma.birthdayConfig.findUnique({ where: { guildId }, select: { calendarChannelId: true, calendarMessageId: true } });
  if (!row?.calendarChannelId || !row.calendarMessageId) return;
  const channel = await client.channels.fetch(row.calendarChannelId).catch(() => null);
  if (channel?.isTextBased()) await channel.messages.delete(row.calendarMessageId).catch(() => null);
  await prisma.birthdayConfig.update({ where: { guildId }, data: { calendarMessageId: null } });
}

/**
 * Enregistre des réglages venus du dashboard ou du MCP. Le calendrier qui
 * change de salon efface l'ancien message, qui ne serait plus jamais tenu à jour.
 */
export async function updateBirthdayConfig(client: Client, guildId: string, patch: Partial<BirthdaySettings>): Promise<BirthdaySettings> {
  if ('calendarChannelId' in patch && patch.calendarChannelId !== (await getBirthdayConfig(guildId)).calendarChannelId) {
    await forgetCalendarMessage(client, guildId);
  }
  return saveBirthdayConfig(guildId, patch);
}

/** Objets offrables : ceux du serveur et ceux livrés avec le bot. */
const giftItemScope = (guildId: string) => ({ OR: [{ guildId }, { guildId: null }] });

export async function findGiftItem(guildId: string, itemId: string): Promise<{ id: string } | null> {
  return prisma.rpgItem.findFirst({ where: { id: itemId, ...giftItemScope(guildId) }, select: { id: true } });
}

type BirthdayPatchRefusal = 'ROLE_MISSING' | 'GIFT_ROLE_REFUSED' | 'ITEM_MISSING' | 'CHANNEL_MISSING';

/** Texte des refus pour le MCP, et repli d'un dashboard qui ne connaîtrait pas le code. */
export const BIRTHDAY_PATCH_REFUSALS: Record<BirthdayPatchRefusal, string> = {
  ROLE_MISSING: 'Ce rôle n\'existe pas sur le serveur',
  GIFT_ROLE_REFUSED: 'Le bot ne peut pas offrir ce rôle',
  ITEM_MISSING: 'Cet objet n\'existe pas sur le serveur',
  CHANNEL_MISSING: 'Ce salon n\'existe pas sur le serveur',
};

/**
 * Ce que désignent les réglages existe sur le serveur, et un rôle offert reste
 * acquis : jamais un rôle que le bot ne donnerait pas de lui-même. Renvoie le
 * motif du refus, `null` si rien ne s'y oppose. Hors du cache de ce shard,
 * seul l'objet offert peut être vérifié.
 */
export async function checkBirthdayPatch(client: Client, guildId: string, patch: Partial<BirthdaySettings>): Promise<BirthdayPatchRefusal | null> {
  const guild = client.guilds.cache.get(guildId);
  if (guild && patch.roleId && !guild.roles.cache.has(patch.roleId)) return 'ROLE_MISSING';
  const giftRole = patch.giftRoleId ? guild?.roles.cache.get(patch.giftRoleId) : undefined;
  if (guild && patch.giftRoleId && (!giftRole || !isAutoGrantableRole(giftRole) || !giftRole.editable)) return 'GIFT_ROLE_REFUSED';
  if (patch.giftItemId && !(await findGiftItem(guildId, patch.giftItemId))) return 'ITEM_MISSING';
  const channels = [patch.channelId, patch.reminderChannelId, patch.calendarChannelId];
  if (guild && channels.some((id) => id && !guild.channels.cache.has(id))) return 'CHANNEL_MISSING';
  return null;
}

export async function countBirthdays(guildId: string): Promise<number> {
  return prisma.memberBirthday.count({ where: { guildId } });
}

export interface BirthdayStats {
  signups: Array<{ month: string; count: number }>;
  /** Membres qui acceptent d'apparaître dans le calendrier. */
  visible: number;
}

export async function getBirthdayStats(guildId: string, now = new Date()): Promise<BirthdayStats> {
  const since = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - (SIGNUP_MONTHS - 1), 1));
  const [rows, visible] = await Promise.all([
    prisma.memberBirthday.findMany({ where: { guildId, createdAt: { gte: since } }, select: { createdAt: true } }),
    prisma.memberBirthday.count({ where: { guildId, showInCalendar: true } }),
  ]);
  return { signups: signupsByMonth(rows.map((row) => row.createdAt), now, SIGNUP_MONTHS), visible };
}

export interface UpcomingBirthday extends BirthdayDate {
  userId: string;
  inDays: number;
}

/**
 * Anniversaires des `days` prochains jours, dans le fuseau du serveur, du plus
 * proche au plus lointain. `onlyVisible` ne garde que les membres qui ont
 * accepté d'être montrés : tout ce qui sort du staff passe par là.
 */
export async function listUpcomingBirthdays(
  guildId: string,
  now = new Date(),
  options: { onlyVisible?: boolean; days?: number } = {},
): Promise<UpcomingBirthday[]> {
  const days = options.days ?? BIRTHDAY_UPCOMING_DAYS;
  const today = localDateIn(now, await resolveGuildTimezone(guildId));
  const rows = await prisma.memberBirthday.findMany({
    where: { guildId, month: { in: monthsToScan(today, days) }, ...(options.onlyVisible ? { showInCalendar: true } : {}) },
    select: { userId: true, day: true, month: true },
  });
  return rows
    .map((row) => ({ ...row, inDays: daysUntilBirthday(row, today) }))
    .filter((row) => row.inDays < days)
    .sort((a, b) => a.inDays - b.inDays);
}

/** Jour et mois écrits en toutes lettres (« 14 juillet », « July 14 »). */
export function formatBirthday(date: BirthdayDate, locale: BotLocale): string {
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', timeZone: 'UTC' })
    .format(new Date(Date.UTC(2000, date.month - 1, date.day)));
}

// ─── Annonce ────────────────────────────────────────────────────────────────

/** Date et heure du serveur à cet instant. */
async function guildClock(guildId: string, now: Date): Promise<{ today: CalendarDate; hour: number }> {
  const timezone = await resolveGuildTimezone(guildId);
  return { today: localDateIn(now, timezone), hour: localHourIn(now, timezone) };
}

/**
 * Calendrier du mois : une image de la grille avec la photo de chaque membre au
 * jour de sa fête, et les mêmes noms en texte sous le titre, que les lecteurs
 * d'écran savent lire. Seuls les membres qui l'ont accepté y figurent.
 */
async function renderCalendar(
  client: Client,
  guildId: string,
  today: CalendarDate,
  locale: BotLocale,
): Promise<{ image: Buffer; title: string; byDay: Map<number, string[]> }> {
  const rows = await prisma.memberBirthday.findMany({
    // Le 29 février se fête le 1er mars les années non bissextiles : février est lu avec mars.
    where: { guildId, month: { in: today.month === 3 ? [2, 3] : [today.month] }, showInCalendar: true },
    select: { userId: true, day: true, month: true },
  });
  const byDay = celebratedByDay(rows, today.year, today.month);
  const identities = await getMemberIdentities(client, guildId, [...byDay.values()].flat());

  const monthName = new Intl.DateTimeFormat(locale, { month: 'long', year: 'numeric', timeZone: 'UTC' })
    .format(new Date(Date.UTC(today.year, today.month - 1, 1)));
  const title = m.bday_calendar_title({ month: monthName }, { locale });

  const image = await renderBirthdayCalendar({
    year: today.year,
    month: today.month,
    today,
    locale,
    title,
    byDay,
    members: new Map([...identities].map(([id, identity]) => [id, { displayName: identity.displayName, avatarUrl: identity.avatarUrl || null }])),
  });
  return { image, title, byDay };
}

/** Image du calendrier du mois en cours, telle que le salon la montrerait : pour l'aperçu du dashboard. */
export async function renderCalendarPreview(client: Client, guildId: string, now = new Date()): Promise<Buffer> {
  const today = localDateIn(now, await resolveGuildTimezone(guildId));
  const { image } = await renderCalendar(client, guildId, today, await resolveGuildLocale(guildId));
  return image;
}

async function buildCalendarMessage(
  client: Client,
  guildId: string,
  today: CalendarDate,
  locale: BotLocale,
): Promise<Pick<MessageCreateOptions, 'embeds' | 'files' | 'allowedMentions'>> {
  const { image, title, byDay } = await renderCalendar(client, guildId, today, locale);
  const lines = [...byDay].map(([day, userIds]) =>
    `**${formatBirthday({ day, month: today.month }, locale)}** : ${joinMentions(userIds, locale)}`);

  const embed = new EmbedBuilder()
    .setTitle(title)
    .setDescription(lines.length > 0 ? lines.join('\n').slice(0, 4000) : m.bday_calendar_empty({}, { locale }))
    .setImage(`attachment://${CALENDAR_FILE}`)
    .setFooter({ text: m.bday_calendar_footer({}, { locale }) })
    .setColor(0xF47FFF);
  return {
    embeds: [embed],
    files: [new AttachmentBuilder(image, { name: CALENDAR_FILE })],
    allowedMentions: { parse: [] },
  };
}

/** Balayage à part : le bot Rust reprend les fêtes, l'image du calendrier reste dessinée ici. */
export async function refreshBirthdayCalendars(client: Client, now = new Date()): Promise<void> {
  await refreshCalendars(client, [...client.guilds.cache.keys()], now);
}

async function refreshCalendars(client: Client, guildIds: string[], now: Date): Promise<void> {
  const configs = await prisma.birthdayConfig.findMany({
    where: { guildId: { in: guildIds }, calendarChannelId: { not: null } },
    select: { guildId: true, calendarChannelId: true, calendarMessageId: true, calendarKey: true },
  });

  for (const config of configs) {
    try {
      // Une fois par jour au plus : le jour mis en avant avance, les photos changées suivent.
      const { today } = await guildClock(config.guildId, now);
      const key = dateKey(today);
      if (config.calendarKey === key) continue;
      if (!(await isModuleEnabled(config.guildId, BIRTHDAY_MODULE))) continue;

      const channel = await client.channels.fetch(config.calendarChannelId!).catch(() => null);
      if (!channel?.isSendable()) continue;

      const locale = await resolveGuildLocale(config.guildId);
      const payload = await buildCalendarMessage(client, config.guildId, today, locale);
      // Seul « message inconnu » prouve que le calendrier a été supprimé : une
      // panne passagère remonte et le balayage suivant réessaie, sans doublon.
      const existing = config.calendarMessageId
        ? await channel.messages.fetch(config.calendarMessageId).catch((error: unknown) => {
          if (error instanceof DiscordAPIError && Number(error.code) === RESTJSONErrorCodes.UnknownMessage) return null;
          throw error;
        })
        : null;
      const message = existing
        // `attachments: []` retire l'ancienne image : sans lui, Discord garderait les deux.
        ? await existing.edit({ ...payload, attachments: [] })
        : await channel.send(payload);

      await prisma.birthdayConfig.update({
        where: { guildId: config.guildId },
        data: { calendarMessageId: message.id, calendarKey: key },
      });
    } catch (error) {
      logger.warn('Birthdays', `Calendrier impossible sur ${config.guildId} :`, error);
    }
  }
}
