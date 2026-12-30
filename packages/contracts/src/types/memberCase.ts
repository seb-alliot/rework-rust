/**
 * Sanctions, roles et historique d'identite, tels que l'API du bot les echange.
 *
 * Types purs, sans dependance a Prisma ni a discord.js.
 */

export type DashboardSanctionType = 'WARN' | 'KICK' | 'TIMEOUT' | 'TEMP_BAN' | 'BAN' | 'SOFTBAN' | 'JAIL';
export type DashboardSanctionStatus = 'ACTIVE' | 'RESOLVED' | 'FAILED';

export type DashboardRole = {
  id: string;
  name: string;
  mention: string;
  permissions: string[];
  position?: number;
  color?: string;
};

export type SanctionItem = {
  id: string;
  type: DashboardSanctionType;
  status: DashboardSanctionStatus;
  targetUserId: string;
  targetTag: string;
  moderatorUserId: string;
  moderatorTag: string;
  reason: string;
  durationSeconds: number | null;
  /** Gravite d'un warn ; 0 = rappel, qui ne compte dans aucun seuil. */
  weight: number;
  expiresAt: string | null;
  createdAt: string;
  resolvedAt: string | null;
  resolutionNote: string | null;
  /** Non nul = sanction archivee : desactivee mais conservee. */
  archivedAt: string | null;
  archiveReason: string | null;
  /** false = contestation verrouillee : le membre ne peut plus faire appel. */
  appealable: boolean;
  appealLockReason: string | null;
  /** Serveur du réseau où la sanction a été prononcée (null : hors réseau ou antérieure). */
  originGuildId?: string | null;
};

export type SanctionReportItem = {
  id: string;
  sanctionId: string | null;
  staffPseudo: string;
  incidentAt: string;
  memberPseudo: string;
  memberReference: string;
  sanctionType: DashboardSanctionType;
  sanctionDurationLabel: string | null;
  brokenRules: string;
  detailedReason: string;
  evidenceLinks: string[];
  additionalNotes: string | null;
  createdByUserId: string;
  createdByTag: string | null;
  createdAt: string;
};

export type MemberHistoryField = 'username' | 'displayName' | 'avatar' | 'bio' | 'tag' | 'pronouns';
