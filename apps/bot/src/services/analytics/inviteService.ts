import { type Invite } from 'discord.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

// ── Provenance automatique des invitations créées par Kotbo ──────────────────

/** Longueur max d'une provenance, alignée sur la limite du tableau de bord. */
const SOURCE_LABEL_MAX_LENGTH = 60;

/**
 * Construit une provenance au format `Fonctionnalité-Détail` (ex. `Link-Les nerds`)
 * pour que les invitations d'une même fonctionnalité restent regroupables.
 */
export function buildInviteSourceLabel(prefix: string, detail?: string | null): string {
  const cleaned = detail?.trim().replace(/\s+/g, ' ') ?? '';
  const label = cleaned ? `${prefix}-${cleaned}` : prefix;
  return label.length > SOURCE_LABEL_MAX_LENGTH
    ? `${label.slice(0, SOURCE_LABEL_MAX_LENGTH - 1)}…`
    : label;
}

/**
 * Provenances posées automatiquement sur les invitations que le bot crée lui-même.
 * Les invitations créées par les membres restent sans provenance tant qu'elle
 * n'est pas nommée depuis le tableau de bord.
 */
export const INVITE_SOURCE = {
  /** Invitation affichée dans le topic du salon lié : elle amène les membres de l'autre serveur. */
  channelLink: (linkedGuildName?: string | null) => buildInviteSourceLabel('Link', linkedGuildName),
  /** Invitation partagée pour appairer deux salons (serveur distant encore inconnu). */
  channelLinkPairing: () => buildInviteSourceLabel('Link', 'Appairage'),
  /** Onboarding d'un staff vers le serveur staff. */
  staffOnboarding: (mainGuildName?: string | null) => buildInviteSourceLabel('Staff', mainGuildName),
  /** Réinvitation automatique après un déclenchement du honeypot. */
  honeypot: () => buildInviteSourceLabel('Honeypot', 'Réinvitation'),
  /** Retour d'un membre dont l'appel de bannissement a été accepté. */
  banAppeal: () => buildInviteSourceLabel('Appel', 'Ban'),
  /** Invitation recréée après validation staff (garde-invitations). */
  inviteApproval: () => buildInviteSourceLabel('Validation', 'Staff'),
  /** Invitation générée depuis le panneau d'administration Kotbo. */
  supportAdmin: () => buildInviteSourceLabel('Support', 'Kotbo'),
  /** Invitation créée via un outil MCP, tracée par nom de clé quand il est connu. */
  mcp: (keyName?: string | null) => buildInviteSourceLabel('MCP', keyName),
} as const;

/**
 * Attribue une provenance à une invitation, en créant l'enregistrement si la
 * synchronisation Discord n'est pas encore passée dessus.
 */
export async function tagInviteSource(params: {
  guildId: string;
  code: string;
  sourceLabel: string;
  inviterId?: string | null;
  inviterTag?: string | null;
  uses?: number;
  maxUses?: number | null;
  expiresAt?: Date | null;
  isTemporary?: boolean;
}): Promise<void> {
  const sourceLabel = buildInviteSourceLabel(params.sourceLabel);
  try {
    await prisma.guildInvite.upsert({
      where: { code: params.code },
      update: { sourceLabel },
      create: {
        guildId: params.guildId,
        code: params.code,
        sourceLabel,
        inviterId: params.inviterId ?? null,
        inviterTag: params.inviterTag ?? null,
        uses: params.uses ?? 0,
        maxUses: params.maxUses ?? null,
        expiresAt: params.expiresAt ?? null,
        isTemporary: params.isTemporary ?? false,
        isDeleted: false,
      },
    });
  } catch (error) {
    logger.warn('Invites', `Impossible d'attribuer la provenance « ${sourceLabel} » à l'invitation ${params.code}: ${String(error)}`);
  }
}

/**
 * Enregistre une invitation fraîchement créée par le bot avec sa provenance.
 * Ne jette jamais : une provenance manquante ne doit pas casser la fonctionnalité appelante.
 */
export async function recordBotInvite(invite: Invite, sourceLabel: string): Promise<void> {
  const guildId = invite.guild?.id;
  if (!guildId || !invite.code) return;

  await tagInviteSource({
    guildId,
    code: invite.code,
    sourceLabel,
    inviterId: invite.inviter?.id ?? null,
    inviterTag: invite.inviter?.tag ?? invite.inviter?.username ?? null,
    uses: invite.uses ?? 0,
    maxUses: invite.maxUses ?? null,
    expiresAt: invite.expiresAt ? new Date(invite.expiresAt) : null,
    isTemporary: invite.temporary ?? false,
  });
}
