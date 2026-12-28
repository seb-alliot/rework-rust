/**
 * Routes dashboard de l'automod des tags.
 *
 *   GET    /tag-automod                 réglages, règles, chiffres du serveur
 *   PATCH  /tag-automod                 réglages
 *   GET    /tag-automod/search?q=       serveurs et tags recensés par Kotbo
 *   POST   /tag-automod/rules           nouvelle règle
 *   PATCH  /tag-automod/rules/:id       modification
 *   DELETE /tag-automod/rules/:id       suppression
 *   GET    /tag-automod/events          journal (curseur `before`)
 *   POST   /tag-automod/scan            aperçu (règle brouillon ou configuration)
 *   POST   /tag-automod/rescan          application à tout le serveur
 */
import { Prisma } from '@prisma/client';
import { Hono, type Context } from 'hono';
import { isTagPresetCategory, normalizeTagList, tagPatternMaxLength } from '@kotbo/shared';
import type { Client, Guild } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { broadcastDashboardStateChange, getGuildName, pushAudit } from '../../../shared.js';
import { auditUserOf, fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import {
  applyTagRescan,
  invalidateTagAutomod,
  scanTagMembers,
} from '../../../../services/moderation/tagAutomod/tagAutomodService.js';
import { normalizeTagAction, type RuleLike } from '../../../../services/moderation/tagAutomod/tagRules.js';
import { MAX_AUTO_SANCTION_DURATION_MIN } from '../../../../services/moderation/autoSanction.js';

const MAX_RULES = 100;
const SNOWFLAKE = /^\d{17,20}$/;

type Body = Record<string, unknown>;

const bool = (v: unknown): boolean | undefined => (typeof v === 'boolean' ? v : undefined);
function int(v: unknown, min: number, max: number): number | undefined {
  return typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, Math.round(v))) : undefined;
}
function optInt(v: unknown, min: number, max: number): number | null | undefined {
  return v === null ? null : int(v, min, max);
}
function oneOf<T extends string>(v: unknown, values: readonly T[]): T | undefined {
  return values.includes(v as T) ? (v as T) : undefined;
}
function ids(v: unknown): string[] | undefined {
  return Array.isArray(v) ? [...new Set(v.filter((x): x is string => typeof x === 'string' && SNOWFLAKE.test(x)))].slice(0, 100) : undefined;
}
function action(v: unknown): string | undefined {
  return typeof v === 'string' ? normalizeTagAction(v) : undefined;
}

/** Réglages modifiables, validés un par un ; les clés inconnues sont ignorées. */
function parseConfig(body: Body): Prisma.TagAutomodConfigUncheckedUpdateInput {
  const out: Record<string, unknown> = {
    enabled: bool(body.enabled),
    testMode: bool(body.testMode),
    onJoin: bool(body.onJoin),
    onTagChange: bool(body.onTagChange),
    exemptRoleIds: ids(body.exemptRoleIds),
    exemptUserIds: ids(body.exemptUserIds),
    alertChannelId: body.alertChannelId === null ? null : typeof body.alertChannelId === 'string' && SNOWFLAKE.test(body.alertChannelId) ? body.alertChannelId : undefined,
    allowlistOnly: bool(body.allowlistOnly),
    allowlistAction: action(body.allowlistAction),
    allowlistDurationMin: optInt(body.allowlistDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
    sharedListEnabled: bool(body.sharedListEnabled),
    sharedListAction: action(body.sharedListAction),
    sharedListDurationMin: optInt(body.sharedListDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
    presetCategories: Array.isArray(body.presetCategories) ? [...new Set(body.presetCategories.filter(isTagPresetCategory))] : undefined,
    presetAction: action(body.presetAction),
    presetDurationMin: optInt(body.presetDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
    presetExcluded: Array.isArray(body.presetExcluded) ? normalizeTagList(body.presetExcluded).slice(0, 100) : undefined,
    waveEnabled: bool(body.waveEnabled),
    waveMode: oneOf(body.waveMode, ['ADAPTIVE', 'FIXED'] as const),
    wavePreset: oneOf(body.wavePreset, ['SOFT', 'NORMAL', 'STRICT'] as const),
    waveThreshold: int(body.waveThreshold, 2, 100),
    waveWindowSec: int(body.waveWindowSec, 10, 3600),
    waveAction: action(body.waveAction),
    waveDurationMin: optInt(body.waveDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
    waveBlockHours: int(body.waveBlockHours, 0, 24 * 30),
    waveReportFleet: bool(body.waveReportFleet),
    newAccountEnabled: bool(body.newAccountEnabled),
    newAccountDays: int(body.newAccountDays, 1, 365),
    newAccountScope: oneOf(body.newAccountScope, ['ANY', 'UNKNOWN'] as const),
    newAccountAction: action(body.newAccountAction),
    newAccountDurationMin: optInt(body.newAccountDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
    massAdoptEnabled: bool(body.massAdoptEnabled),
    massAdoptThreshold: int(body.massAdoptThreshold, 2, 100),
    massAdoptWindowMin: int(body.massAdoptWindowMin, 1, 24 * 60),
    massAdoptAction: action(body.massAdoptAction),
    impersonationEnabled: bool(body.impersonationEnabled),
    impersonationAction: action(body.impersonationAction),
    impersonationDurationMin: optInt(body.impersonationDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN),
  };
  for (const key of Object.keys(out)) if (out[key] === undefined) delete out[key];
  return out as Prisma.TagAutomodConfigUncheckedUpdateInput;
}

type RuleInput = Omit<Prisma.TagAutomodRuleUncheckedCreateInput, 'guildId'>;

/** Règle complète et cohérente, ou message d'erreur. */
function parseRule(body: Body, partial = false): { rule: Partial<RuleInput> } | { error: string } {
  const rule: Partial<RuleInput> = {};
  if (body.name !== undefined || !partial) {
    const name = typeof body.name === 'string' ? body.name.trim().slice(0, 80) : '';
    if (!name) return { error: 'Donne un nom à la règle.' };
    rule.name = name;
  }
  if (body.enabled !== undefined) rule.enabled = Boolean(body.enabled);
  if (body.effect !== undefined || !partial) rule.effect = oneOf(body.effect, ['BLOCK', 'ALLOW'] as const) ?? 'BLOCK';

  if (body.targetType !== undefined || !partial) {
    const targetType = oneOf(body.targetType, ['SERVER', 'TEXT'] as const);
    if (!targetType) return { error: 'Choisis un serveur ou un texte de tag.' };
    rule.targetType = targetType;
    if (targetType === 'SERVER') {
      if (typeof body.targetGuildId !== 'string' || !SNOWFLAKE.test(body.targetGuildId)) return { error: 'Serveur invalide.' };
      rule.targetGuildId = body.targetGuildId;
      rule.targetName = typeof body.targetName === 'string' ? body.targetName.slice(0, 100) : null;
      rule.targetIcon = typeof body.targetIcon === 'string' && body.targetIcon.startsWith('https://cdn.discordapp.com/') ? body.targetIcon : null;
      rule.pattern = null;
    } else {
      const pattern = typeof body.pattern === 'string' ? body.pattern.trim() : '';
      if (!pattern) return { error: 'Saisis le texte du tag.' };
      const matchMode = oneOf(body.matchMode, ['EXACT', 'CONTAINS', 'REGEX'] as const) ?? 'EXACT';
      const maxLength = tagPatternMaxLength(matchMode);
      if (pattern.length > maxLength) return { error: `Le texte du tag fait ${maxLength} caractères au plus.` };
      if (matchMode === 'REGEX') {
        try {
          new RegExp(pattern, 'iu');
        } catch {
          return { error: 'Expression régulière invalide.' };
        }
      }
      rule.pattern = pattern;
      rule.matchMode = matchMode;
      rule.targetGuildId = null;
    }
  }

  if (body.action !== undefined || !partial) rule.action = action(body.action) ?? 'ALERT';
  if (body.durationMin !== undefined) rule.durationMin = optInt(body.durationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN) ?? null;
  if (body.roleId !== undefined) rule.roleId = typeof body.roleId === 'string' && SNOWFLAKE.test(body.roleId) ? body.roleId : null;
  if (rule.action === 'ROLE' && !rule.roleId && !partial) return { error: 'Choisis le rôle à ajouter.' };
  if (body.message !== undefined) rule.message = typeof body.message === 'string' && body.message.trim() ? body.message.slice(0, 1500) : null;
  if (body.escalateAfterMin !== undefined) rule.escalateAfterMin = optInt(body.escalateAfterMin, 1, 7 * 24 * 60) ?? null;
  if (body.escalateAction !== undefined) rule.escalateAction = body.escalateAction === null ? null : action(body.escalateAction) ?? null;
  if (body.escalateDurationMin !== undefined) rule.escalateDurationMin = optInt(body.escalateDurationMin, 1, MAX_AUTO_SANCTION_DURATION_MIN) ?? null;
  if (body.source !== undefined) rule.source = oneOf(body.source, ['MANUAL', 'TEMPLATE'] as const) ?? 'MANUAL';
  return { rule };
}

const DEFAULT_CONFIG = {
  enabled: false, testMode: false, onJoin: true, onTagChange: true, exemptRoleIds: [], exemptUserIds: [], alertChannelId: null,
  allowlistOnly: false, allowlistAction: 'ALERT', allowlistDurationMin: null,
  sharedListEnabled: false, sharedListAction: 'ALERT', sharedListDurationMin: null,
  presetCategories: [], presetAction: 'ALERT', presetDurationMin: null, presetExcluded: [],
  waveEnabled: false, waveMode: 'ADAPTIVE', wavePreset: 'NORMAL', waveThreshold: 5, waveWindowSec: 120, waveAction: 'JAIL',
  waveDurationMin: null, waveBlockHours: 24, waveReportFleet: true,
  newAccountEnabled: false, newAccountDays: 7, newAccountScope: 'UNKNOWN', newAccountAction: 'ALERT', newAccountDurationMin: null,
  massAdoptEnabled: false, massAdoptThreshold: 5, massAdoptWindowMin: 60, massAdoptAction: 'ALERT',
  impersonationEnabled: false, impersonationAction: 'ALERT', impersonationDurationMin: null,
};

function draftRule(body: Body): RuleLike | null {
  const parsed = parseRule(body);
  if ('error' in parsed) return null;
  const r = parsed.rule;
  return {
    id: 'draft', name: r.name ?? '', enabled: true, effect: r.effect ?? 'BLOCK', targetType: r.targetType ?? 'SERVER',
    targetGuildId: r.targetGuildId ?? null, pattern: r.pattern ?? null, matchMode: r.matchMode ?? 'EXACT', action: r.action ?? 'ALERT',
    durationMin: null, roleId: null, message: null, escalateAfterMin: null, escalateAction: null, escalateDurationMin: null, expiresAt: null,
  };
}

export function createTagAutomodRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/tag-automod';
  const gate = guildRoute(client);

  const guildOf = (guildId: string): Guild | null => client.guilds.cache.get(guildId) ?? null;
  const audit = (c: Context, action: string, details: string) => {
    const guildId = c.req.param('guildId')!;
    return pushAudit(guildId, {
      user: auditUserOf(c),
      action,
      context: getGuildName(client, guildId),
      module: 'Automod des tags',
      eventType: 'Manuel',
      details,
      channelId: null,
    });
  };
  const changed = (guildId: string) => {
    invalidateTagAutomod(guildId);
    broadcastDashboardStateChange(guildId, 'tag_automod_updated');
  };

  router.onError((err, c) => fail(c, err, 'Erreur de l\'automod des tags', 'TagAutomodAPI'));

  router.patch(base, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const body = await readBody<Body>(c);
    if (!body || typeof body !== 'object' || Array.isArray(body)) return send(c, { error: 'Payload invalide' }, 400);
    const data = parseConfig(body);
    const config = await prisma.tagAutomodConfig.upsert({
      where: { guildId },
      create: { ...(data as Prisma.TagAutomodConfigUncheckedCreateInput), guildId },
      update: data,
    });
    await audit(c, 'Réglages de l\'automod des tags', `Champs : ${Object.keys(data).join(', ')}`);
    changed(guildId);
    return send(c, { config: { ...DEFAULT_CONFIG, ...config } });
  });

  router.post(`${base}/rules`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const body = await readBody<Body>(c);
    const parsed = parseRule(body ?? {});
    if ('error' in parsed) return send(c, { error: parsed.error }, 400);
    const count = await prisma.tagAutomodRule.count({ where: { guildId } });
    if (count >= MAX_RULES) return send(c, { error: `${MAX_RULES} règles au plus par serveur.` }, 400);
    const rule = await prisma.tagAutomodRule.create({
      data: { ...(parsed.rule as RuleInput), guildId, createdBy: c.var.dashboardUser.userId ?? null },
    });
    await audit(c, 'Nouvelle règle de l\'automod des tags', `${rule.name} (${rule.effect} ${rule.targetType} → ${rule.action})`);
    changed(guildId);
    return send(c, { rule }, 201);
  });

  router.on(['PATCH', 'DELETE'], `${base}/rules/:id`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const id = c.req.param('id');
    const existing = await prisma.tagAutomodRule.findFirst({ where: { id, guildId } });
    if (!existing) return send(c, { error: 'Règle introuvable' }, 404);
    if (c.req.method === 'DELETE') {
      await prisma.tagAutomodRule.delete({ where: { id } });
      await audit(c, 'Règle de l\'automod des tags supprimée', existing.name);
      changed(guildId);
      return send(c, { ok: true });
    }
    const body = await readBody<Body>(c);
    const parsed = parseRule(body ?? {}, true);
    if ('error' in parsed) return send(c, { error: parsed.error }, 400);
    // Une règle de vague modifiée à la main devient permanente.
    const rule = await prisma.tagAutomodRule.update({
      where: { id },
      data: { ...parsed.rule, ...(existing.source === 'WAVE' && body?.permanent === true ? { source: 'MANUAL', expiresAt: null } : {}) },
    });
    await audit(c, 'Règle de l\'automod des tags modifiée', rule.name);
    changed(guildId);
    return send(c, { rule });
  });

  router.post(`${base}/rescan`, ...gate, async (c) => {
    const guild = guildOf(c.req.param('guildId'));
    if (!guild) return send(c, { error: 'Kotbo n\'est pas sur ce serveur.' }, 404);
    const count = await applyTagRescan(guild);
    await audit(c, 'Analyse des tags du serveur', `${count} membre(s) concerné(s)`);
    return send(c, { started: true, count });
  });

  router.post(`${base}/scan`, ...gate, async (c) => {
    const guild = guildOf(c.req.param('guildId'));
    if (!guild) return send(c, { error: 'Kotbo n\'est pas sur ce serveur.' }, 404);
    const body = await readBody<Body>(c);
    const draft = body?.draft && typeof body.draft === 'object' ? draftRule(body.draft as Body) : undefined;
    if (body?.draft && !draft) return send(c, { error: 'Règle incomplète' }, 400);
    const result = await scanTagMembers(guild, draft ?? undefined);
    return send(c, { ...result, matches: result.matches.slice(0, 200), total: result.matches.length });
  });

  return router;
}
