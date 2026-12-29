/**
 * Règles de la cellule de suivi, sans accès à la base ni à Discord.
 *
 * La composition de la cellule décide qui lit les dossiers. Le journal
 * d'audit doit donc dire qui a été ajouté ou retiré, pas seulement combien :
 * sinon un ajout discret de soi-même à l'équipe passerait inaperçu.
 */
import { DAY_MS } from './wellbeingPolicyShared.js';
import { E } from '../../utils/emojis.js';
import type { BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

export interface WellbeingAccessLists {
  enabled: boolean;
  requireReason: boolean;
  teamRoleIds: string[];
  teamUserIds: string[];
  directorRoleIds: string[];
  directorUserIds: string[];
  alertChannelId?: string | null;
  alertUserIds?: string[];
  alertEvents?: string[];
  breakGlassApproval?: boolean;
  reportEnabled?: boolean;
  staleCriticalDays?: number;
  crisisProtocol?: boolean;
  followUpDays?: number;
  sanctionSignal?: boolean;
  distressWatch?: boolean;
  networkPool?: boolean;
  profileRetentionMonths?: number;
}

export interface WellbeingAccess {
  isTeamMember: boolean;
  /** Propriétaire, ou membre ou rôle désigné : peut déclencher un accès d'urgence. */
  isDirector: boolean;
  /** La composition décide qui lit les dossiers : seul le propriétaire la modifie. */
  canConfigure: boolean;
  canReadCases: boolean;
  /** L'accès d'urgence sert à lire : créer, modifier ou noter reste à la cellule. */
  canWriteCases: boolean;
}

export function idListChange(before: readonly string[], after: readonly string[]): { added: string[]; removed: string[] } {
  return {
    added: after.filter((id) => !before.includes(id)),
    removed: before.filter((id) => !after.includes(id)),
  };
}

// ── Accès d'urgence ────────────────────────────────────────────────────────

export function isBreakGlassActive(log: { status: string; expiresAt: Date }, now: Date): boolean {
  return log.status === 'APPROVED' && log.expiresAt.getTime() > now.getTime();
}

/** Module inscrit au journal d'audit pour les gestes de la cellule. */
export const WELLBEING_AUDIT_MODULE = 'Suivi confidentiel';

/** Nom de base (anglais) de la commande Discord : ses usages ne sont pas comptés par membre. */
export const WELLBEING_COMMAND = 'confidential';

// ── Appartenance par rôle Discord ──────────────────────────────────────────

export interface RoleDelta {
  added: string[];
  removed: string[];
}

function roleIdsOf(changes: ReadonlyArray<{ key: string; new?: unknown }>, key: '$add' | '$remove'): string[] {
  const value = changes.find((change) => change.key === key)?.new;
  return Array.isArray(value)
    ? value.map((role) => (role as { id?: unknown })?.id).filter((id): id is string => typeof id === 'string')
    : [];
}

/** Rôles ajoutés et retirés d'une entrée d'audit `MemberRoleUpdate`. */
export function roleDeltaFromChanges(changes: ReadonlyArray<{ key: string; new?: unknown }> | null | undefined): RoleDelta {
  return { added: roleIdsOf(changes ?? [], '$add'), removed: roleIdsOf(changes ?? [], '$remove') };
}

export interface CellMembershipChange {
  roleId: string;
  scope: 'team' | 'direction';
  change: 'added' | 'removed';
}

/** Changements d'un membre qui touchent un rôle de la cellule ou de la direction. */
export function cellMembershipChanges(config: WellbeingAccessLists | null, delta: RoleDelta): CellMembershipChange[] {
  if (!config) return [];
  const scopeOf = (roleId: string): 'team' | 'direction' | null =>
    config.teamRoleIds.includes(roleId) ? 'team' : config.directorRoleIds.includes(roleId) ? 'direction' : null;
  const of = (roleIds: string[], change: 'added' | 'removed') => roleIds.flatMap((roleId) => {
    const scope = scopeOf(roleId);
    return scope ? [{ roleId, scope, change }] : [];
  });
  return [...of(delta.added, 'added'), ...of(delta.removed, 'removed')];
}

/**
 * Seul le propriétaire fait entrer quelqu'un dans la cellule ou la direction :
 * un ajout par un autre membre, par Kotbo lui-même (niveaux, boutique, menus
 * de rôles, workflows...) ou par un auteur inconnu est annulé.
 */
export function shouldRevertCellRoleGrant(executorId: string | null, ownerId: string): boolean {
  return executorId !== ownerId;
}

// ── Revue périodique des accès ─────────────────────────────────────────────

/** Le propriétaire reconfirme la composition de la cellule à ce rythme. */
export const ACCESS_REVIEW_DAYS = 30;

interface AccessReviewState {
  createdAt: Date;
  accessReviewedAt: Date | null;
  accessReviewSentAt: Date | null;
}

/** Composition non confirmée depuis `ACCESS_REVIEW_DAYS` jours (ou depuis la création). */
export function accessReviewDue(config: AccessReviewState, now: Date): boolean {
  const since = config.accessReviewedAt ?? config.createdAt;
  return now.getTime() - since.getTime() >= ACCESS_REVIEW_DAYS * DAY_MS;
}

/** Rappel au propriétaire : quand la revue est due, au plus une fois par période. */
export function shouldSendAccessReview(config: AccessReviewState, now: Date): boolean {
  if (!accessReviewDue(config, now)) return false;
  return !config.accessReviewSentAt || now.getTime() - config.accessReviewSentAt.getTime() >= ACCESS_REVIEW_DAYS * DAY_MS;
}

/** Message privé au propriétaire : qui lit les dossiers aujourd'hui. */
export function accessReviewMessage(
  guildName: string,
  lists: Pick<WellbeingAccessLists, 'teamUserIds' | 'teamRoleIds' | 'directorUserIds' | 'directorRoleIds'>,
  nameOf: (id: string) => string,
  locale: BotLocale = 'fr',
): string {
  const o = { locale };
  const line = (icon: string, label: string, ids: readonly string[]) =>
    m.y5_wellbeingAccessPolicy_review_line({ label: `${icon} **${label}**`, names: ids.length > 0 ? ids.map(nameOf).join(', ') : m.y5_wellbeingAccessPolicy_review_none({}, o) }, o);
  const block = (icon: string, title: string, userIds: readonly string[], roleIds: readonly string[]) => [
    `${icon} **${title}**`,
    line(E.profile, m.y5_wellbeingAccessPolicy_users({}, o), userIds),
    line(E.shield, m.y5_wellbeingAccessPolicy_roles({}, o), roleIds),
  ];
  return [
    `### ${E.lock} ${m.y5_wellbeingAccessPolicy_review_intro({ server: guildName }, o)}`,
    m.y5_wellbeingAccessPolicy_review_readers({}, o),
    '',
    ...block(E.moderation, m.y5_wellbeingAccessPolicy_team_heading({}, o), lists.teamUserIds, lists.teamRoleIds),
    '',
    ...block(E.crown, m.y5_wellbeingAccessPolicy_director_heading({}, o), lists.directorUserIds, lists.directorRoleIds),
    '',
    m.y5_wellbeingAccessPolicy_review_outro({}, o),
    `-# ${E.clock} ${m.y5_wellbeingAccessPolicy_review_footer({ days: ACCESS_REVIEW_DAYS }, o)}`,
  ].join('\n');
}

// ── Session récente ────────────────────────────────────────────────────────

/** Ancienneté maximale de la connexion au dashboard pour lire les dossiers. */
export const WELLBEING_SESSION_MAX_HOURS = 12;

// ── Membres de la cellule ──────────────────────────────────────────────────

/** Membres de la cellule parmi les membres du serveur : désignés, ou par rôle. */
export function cellMemberIds(
  lists: Pick<WellbeingAccessLists, 'teamUserIds' | 'teamRoleIds'>,
  members: ReadonlyArray<{ id: string; roleIds: readonly string[] }>,
): string[] {
  const ids = new Set(lists.teamUserIds);
  for (const member of members) if (member.roleIds.some((id) => lists.teamRoleIds.includes(id))) ids.add(member.id);
  return [...ids];
}

/** Délai minimal entre deux chargements complets des membres d'un serveur. */
export const MEMBER_LOAD_INTERVAL_MS = 10 * 60 * 1000;

/**
 * Faut-il charger tous les membres du serveur pour connaître la cellule ? Seuls
 * les rôles l'exigent (un membre absent du cache n'y serait pas compté), et
 * seulement si le cache est incomplet, sans recommencer avant 10 minutes.
 */
export function shouldLoadAllMembers(state: {
  teamRoleIds: readonly string[];
  cacheSize: number;
  memberCount: number;
  lastLoadedAt: number | undefined;
  now: number;
}): boolean {
  if (state.teamRoleIds.length === 0 || state.cacheSize >= state.memberCount) return false;
  return state.lastLoadedAt === undefined || state.now - state.lastLoadedAt >= MEMBER_LOAD_INTERVAL_MS;
}

// ── Dissolution différée ───────────────────────────────────────────────────

/** Une désactivation de la cellule n'a d'effet qu'après ce délai, annoncé à la cellule. */
export const DISSOLUTION_DELAY_HOURS = 24;

export function dissolutionDue(at: Date | null, now: Date): boolean {
  return !!at && at.getTime() <= now.getTime();
}

// ── Journal exportable ─────────────────────────────────────────────────────

export interface JournalRow {
  date: Date;
  source: string;
  actor: string;
  action: string;
  details: string;
}
