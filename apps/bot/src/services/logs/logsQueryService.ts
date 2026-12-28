/**
 * Lecture agrégée du journal d'audit (`DashboardAuditLog`) pour la page
 * Journaux : activité par créneau, liste à curseur. Les agrégats se font en SQL
 * (jamais de chargement des lignes en mémoire).
 *
 * Source `staff` = actions du dashboard (`eventType <> 'Discord'`), source
 * `discord` = évènements Discord (`eventType = 'Discord'`).
 */
import { Prisma } from '@prisma/client';
import {
  isSensitiveLogAction,
  type LogAuditEntry,
  type LogFilters,
  type LogSource,
} from '@kotbo/shared';
import { prismaRead } from '../../utils/db.js';

const SNOWFLAKE = /^\d{5,25}$/;
const MAX_ITEMS = 50;
const MAX_TEXT = 100;

/** Conservation maximale interrogeable (le journal n'est pas purgé : plafond de sûreté). */
export const LOG_MAX_RETENTION_DAYS = 365;

const escapeLike = (value: string) => value.replace(/[%_\\]/g, (ch) => `\\${ch}`);

/** Liste de valeurs de requête : répétées ou séparées par des virgules, dédoublonnées et bornées. */
export function parseList(raw: string[] | undefined, validate?: (v: string) => boolean): string[] {
  const out = new Set<string>();
  for (const part of raw ?? []) {
    for (const item of part.split(',')) {
      const value = item.trim().slice(0, MAX_TEXT);
      if (value && (!validate || validate(value))) out.add(value);
      if (out.size >= MAX_ITEMS) return [...out];
    }
  }
  return [...out];
}

/** Le même filtre, en clause Prisma (liste) ... */
export function auditWhere(guildId: string, source: LogSource, filters: LogFilters, from: Date, to: Date): Prisma.DashboardAuditLogWhereInput {
  const and: Prisma.DashboardAuditLogWhereInput[] = [];
  if (filters.who.length) {
    and.push({
      OR: filters.who.map((w) => SNOWFLAKE.test(w)
        ? { user: { contains: `(${w})` } }
        : { user: { contains: w, mode: 'insensitive' as const } }),
    });
  }
  if (filters.module.length) and.push({ module: { in: filters.module } });
  if (filters.channel.length) and.push({ channelId: { in: filters.channel } });
  if (filters.q) {
    const contains = { contains: filters.q, mode: 'insensitive' as const };
    and.push({ OR: [{ action: contains }, { details: contains }, { user: contains }, { module: contains }, { context: contains }] });
  }
  return {
    guildId,
    eventType: source === 'discord' ? 'Discord' : { not: 'Discord' },
    dateIso: { gte: from, lt: to },
    AND: and,
  };
}

/** ... et en fragment SQL (agrégats). Garder les deux synchronisés. */
export function auditWhereSql(guildId: string, source: LogSource, filters: LogFilters, from: Date, to: Date): Prisma.Sql {
  const parts: Prisma.Sql[] = [
    Prisma.sql`"guildId" = ${guildId}`,
    source === 'discord' ? Prisma.sql`"eventType" = 'Discord'` : Prisma.sql`"eventType" <> 'Discord'`,
    Prisma.sql`"dateIso" >= ${from} AND "dateIso" < ${to}`,
  ];
  if (filters.who.length) {
    parts.push(Prisma.sql`(${Prisma.join(filters.who.map((w) => SNOWFLAKE.test(w)
      ? Prisma.sql`"user" LIKE ${`%(${escapeLike(w)})%`}`
      : Prisma.sql`"user" ILIKE ${`%${escapeLike(w)}%`}`), ' OR ')})`);
  }
  if (filters.module.length) parts.push(Prisma.sql`"module" IN (${Prisma.join(filters.module)})`);
  if (filters.channel.length) parts.push(Prisma.sql`"channelId" IN (${Prisma.join(filters.channel)})`);
  if (filters.q) {
    const like = `%${escapeLike(filters.q)}%`;
    parts.push(Prisma.sql`("action" ILIKE ${like} OR "details" ILIKE ${like} OR "user" ILIKE ${like} OR "module" ILIKE ${like} OR "context" ILIKE ${like})`);
  }
  return Prisma.join(parts, ' AND ');
}

type AuditRow = {
  id: string; user: string; action: string; context: string; module: string;
  eventType: string; details: string; dateIso: Date; channelId: string | null;
};

/** Grade cité par une entrée « staff » : le journal n'écrit que son nom. */
export function gradeNameOf(details: string): string | null {
  return (/^Grade changé pour [^:]+: (.+)$/.exec(details) ?? /^Nouveau membre staff: .*\(([^()]+)\) \(Tutorat: /.exec(details))?.[1]?.trim() ?? null;
}

/** Ajoute à chaque entrée de grade le rôle Discord lié, pour ouvrir sa fiche. */
export async function withGradeRoles<T extends object>(guildId: string, entries: T[], textOf: (entry: T) => string | null): Promise<Array<T & { roleIds?: string[] }>> {
  const gradeOf = (entry: T) => gradeNameOf(textOf(entry) ?? '');
  const names = [...new Set(entries.map(gradeOf).filter((n): n is string => !!n))];
  if (!names.length) return entries;
  const grades = await prismaRead.staffRole.findMany({
    where: { guildId, name: { in: names }, discordRoleId: { not: null } },
    select: { name: true, discordRoleId: true },
  });
  const roleOf = new Map(grades.map((g) => [g.name, g.discordRoleId!]));
  return entries.map((e) => {
    const roleId = roleOf.get(gradeOf(e) ?? '');
    return roleId ? { ...e, roleIds: [roleId] } : e;
  });
}

/**
 * Une action constatée sur Discord ne nomme son auteur que par son pseudo : sans
 * identifiant, la page n'a ni photo ni fiche. On le rajoute sous la forme `pseudo (id)`.
 */
export async function withActorIds<T extends { user: string }>(guildId: string, entries: T[]): Promise<T[]> {
  const names = [...new Set(entries.map((e) => e.user).filter((u) => !/\d{15,25}/.test(u)))];
  if (!names.length) return entries;
  const profiles = await prismaRead.memberProfile.findMany({
    where: { guildId, username: { in: names } },
    select: { userId: true, username: true },
  });
  const idOf = new Map<string | null, string>(profiles.map((p) => [p.username, p.userId]));
  return entries.map((e) => {
    const id = idOf.get(e.user);
    return id ? { ...e, user: `${e.user} (${id})` } : e;
  });
}

export function toLogEntry(row: AuditRow): LogAuditEntry {
  return {
    id: row.id,
    user: row.user,
    action: row.action,
    context: row.context,
    module: row.module,
    eventType: row.eventType,
    source: row.eventType === 'Discord' ? 'discord' : 'dashboard',
    details: row.details,
    dateIso: row.dateIso.toISOString(),
    channelId: row.channelId,
    sensitive: isSensitiveLogAction(row),
  };
}
