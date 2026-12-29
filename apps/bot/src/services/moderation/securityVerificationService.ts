import {
  type ButtonInteraction,
  type Client,
  type GuildMember,
  type Interaction,
  type TextChannel,
  EmbedBuilder,
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
} from 'discord.js';
import crypto from 'node:crypto';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { isAutoGrantableRoleId } from '../../utils/adminLockPermissions.js';
import { LinkedAccountType, LinkedAccountStatus, VerificationStatus, VerificationLevel } from '@prisma/client';
import * as altAccountService from './altAccountService.js';
import {
  deliverVerification,
  type VerificationDeliveryResult,
} from './verificationDeliveryService.js';
import * as m from '../../lib/paraglide/messages.js';
import { getEffectiveLocale, resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';

const VERIFICATION_TOKEN_EXPIRY_MS = 24 * 60 * 60 * 1000; // 24h

export function generateVerificationToken(): string {
  return crypto.randomBytes(32).toString('hex');
}

/** Crée la session et renvoie l'enregistrement complet (id nécessaire pour le repli). */
export async function createVerificationSessionRecord(
  guildId: string,
  userId: string,
  level: VerificationLevel = VerificationLevel.HIGH,
  appealId?: string | null
) {
  await prisma.securityVerification.updateMany({
    where: { guildId, userId, status: VerificationStatus.PENDING },
    data: { status: VerificationStatus.EXPIRED },
  });

  return prisma.securityVerification.create({
    data: {
      guildId,
      userId,
      token: generateVerificationToken(),
      level,
      appealId: appealId || null,
      status: VerificationStatus.PENDING,
      expiresAt: new Date(Date.now() + VERIFICATION_TOKEN_EXPIRY_MS),
    },
  });
}

export async function createVerificationSession(
  guildId: string,
  userId: string,
  level: VerificationLevel = VerificationLevel.HIGH,
  appealId?: string | null
): Promise<string> {
  const verification = await createVerificationSessionRecord(guildId, userId, level, appealId);
  return verification.token;
}

export function buildVerificationUrl(dashboardUrl: string, guildId: string, token: string): string {
  return `${dashboardUrl}/verify/${guildId}/${token}`;
}

/**
 * Délai minimal entre deux demandes de vérification sur le même membre.
 *
 * Chaque demande coupe la parole au membre (timeout de 28 jours) et lui envoie
 * un MP : la relancer en boucle le harcèle sans rien apprendre au staff. Une
 * semaine, c'est une demande par membre et par serveur.
 */
export const VERIFICATION_REQUEST_COOLDOWN_MS = 7 * 24 * 60 * 60 * 1000;

/** Nombre de demandes remontées dans la fiche membre. */
const VERIFICATION_HISTORY_LIMIT = 10;

export type VerificationHistory = {
  entries: Array<{
    id: string;
    status: VerificationStatus;
    level: VerificationLevel;
    requestedAt: Date;
    verifiedAt: Date | null;
    expiresAt: Date | null;
  }>;
  total: number;
  lastRequestedAt: Date | null;
  lastVerifiedAt: Date | null;
  hasPending: boolean;
  cooldownUntil: Date | null;
};

/**
 * Historique des vérifications d'un membre, plus l'état anti-spam associé.
 *
 * Sert à la fois à l'affichage dans la fiche membre et au garde-fou côté API :
 * les deux doivent lire la même règle pour que le bouton grisé et le refus
 * serveur ne se contredisent jamais.
 */
export async function getVerificationHistory(
  guildId: string,
  userId: string,
): Promise<VerificationHistory> {
  const [rows, total] = await Promise.all([
    prisma.securityVerification.findMany({
      where: { guildId, userId },
      orderBy: { createdAt: 'desc' },
      take: VERIFICATION_HISTORY_LIMIT,
      select: {
        id: true,
        status: true,
        level: true,
        createdAt: true,
        verifiedAt: true,
        expiresAt: true,
      },
    }),
    prisma.securityVerification.count({ where: { guildId, userId } }),
  ]);

  const entries = rows.map((row) => ({
    id: row.id,
    status: row.status,
    level: row.level,
    requestedAt: row.createdAt,
    verifiedAt: row.verifiedAt,
    expiresAt: row.expiresAt,
  }));

  const lastRequestedAt = entries[0]?.requestedAt ?? null;
  const lastVerifiedAt = entries.find((entry) => entry.verifiedAt)?.verifiedAt ?? null;
  // Une session encore valide est toujours actionnable par le membre : inutile
  // d'en créer une seconde, elle invaliderait la première.
  const now = Date.now();
  const hasPending = entries.some(
    (entry) => entry.status === VerificationStatus.PENDING
      && (entry.expiresAt?.getTime() ?? 0) > now,
  );

  const cooldownEnd = lastRequestedAt
    ? new Date(lastRequestedAt.getTime() + VERIFICATION_REQUEST_COOLDOWN_MS)
    : null;

  return {
    entries,
    total,
    lastRequestedAt,
    lastVerifiedAt,
    hasPending,
    cooldownUntil: cooldownEnd && cooldownEnd.getTime() > now ? cooldownEnd : null,
  };
}

export function buildVerificationEmbed(
  guildName: string,
  title: string,
  description: string,
  color: string,
  verifyUrl: string,
  locale: BotLocale = 'fr',
): { embed: EmbedBuilder; row: ActionRowBuilder<ButtonBuilder> } {
  const embed = new EmbedBuilder()
    .setTitle(title)
    .setDescription(description)
    .setColor(parseInt(color.replace('#', ''), 16))
    .addFields({
      name: m.x8_secverif_why_name({}, { locale }),
      value: m.x8_secverif_why_value_link({}, { locale }),
    })
    .setFooter({ text: m.x8_secverif_footer({ guildName }, { locale }) })
    .setTimestamp();

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setLabel(m.x8_secverif_verify_button({}, { locale }))
      .setStyle(ButtonStyle.Link)
      .setURL(verifyUrl)
      .setEmoji('🔐'),
  );

  return { embed, row };
}

/**
 * Envoie le lien de vérification à un membre qui vient de rejoindre.
 * Si ses MP sont fermés, le lien est déposé dans un thread privé (ou un ticket)
 * et le staff est notifié - voir verificationDeliveryService.
 */
export async function sendVerificationDM(
  member: GuildMember,
  dashboardUrl: string,
): Promise<VerificationDeliveryResult | null> {
  const guild = member.guild;
  const locale = await resolveGuildLocale(guild.id, guild.preferredLocale);
  const guildConfig = await prisma.guild.findUnique({
    where: { id: guild.id },
    select: {
      verificationEnabled: true,
      verificationEmbedTitle: true,
      verificationEmbedDesc: true,
      verificationEmbedColor: true,
      verificationLevelJoin: true,
    },
  });

  if (!guildConfig?.verificationEnabled) return null;

  const verification = await createVerificationSessionRecord(
    guild.id,
    member.id,
    guildConfig.verificationLevelJoin || VerificationLevel.HIGH
  );
  const verifyUrl = buildVerificationUrl(dashboardUrl, guild.id, verification.token);
  const { embed, row } = buildVerificationEmbed(
    guild.name,
    guildConfig.verificationEmbedTitle,
    guildConfig.verificationEmbedDesc,
    guildConfig.verificationEmbedColor,
    verifyUrl,
    locale,
  );

  const result = await deliverVerification({
    client: member.client,
    guildId: guild.id,
    user: member.user,
    member,
    embed,
    row,
    reason: m.x8_secverif_join_reason({}, { locale }),
    verificationId: verification.id,
  });

  if (result.dmSent) {
    logger.info('SecurityVerif', `DM de vérification envoyé à ${member.user.tag} sur ${guild.name}`);
  }

  return result;
}

export async function sendVerificationEmbed(
  client: Client,
  guildId: string,
  channelId: string,
  _dashboardUrl: string,
): Promise<boolean> {
  const guildConfig = await prisma.guild.findUnique({
    where: { id: guildId },
    select: {
      verificationEmbedTitle: true,
      verificationEmbedDesc: true,
      verificationEmbedColor: true,
    },
  });

  if (!guildConfig) return false;

  const guild = await client.guilds.fetch(guildId).catch(() => null);
  if (!guild) return false;

  const channel = await guild.channels.fetch(channelId).catch(() => null) as TextChannel | null;
  if (!channel) return false;
  const locale = await resolveGuildLocale(guildId, guild.preferredLocale);

  const embed = new EmbedBuilder()
    .setTitle(guildConfig.verificationEmbedTitle)
    .setDescription(guildConfig.verificationEmbedDesc)
    .setColor(parseInt(guildConfig.verificationEmbedColor.replace('#', ''), 16))
    .addFields({
      name: m.x8_secverif_why_name({}, { locale }),
      value: m.x8_secverif_why_value_button({}, { locale }),
    })
    .setFooter({ text: m.x8_secverif_footer({ guildName: guild.name }, { locale }) })
    .setTimestamp();

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(`secverif_start_${guildId}`)
      .setLabel(m.x8_secverif_verify_button({}, { locale }))
      .setStyle(ButtonStyle.Primary)
      .setEmoji('🔐'),
  );

  await channel.send({ embeds: [embed], components: [row], allowedMentions: { parse: [] } });
  return true;
}

export async function handleVerifyButtonClick(
  interaction: ButtonInteraction,
  dashboardUrl: string,
): Promise<void> {
  const guildId = interaction.guildId!;
  const userId = interaction.user.id;
  const locale = await getEffectiveLocale(interaction);

  const guildConfig = await prisma.guild.findUnique({
    where: { id: guildId },
    select: {
      verificationLevelCommand: true,
    },
  });

  const existing = await prisma.securityVerification.findFirst({
    where: {
      guildId,
      userId,
      status: VerificationStatus.PENDING,
      expiresAt: { gt: new Date() },
    },
  });

  let token: string;
  if (existing) {
    token = existing.token;
  } else {
    token = await createVerificationSession(
      guildId,
      userId,
      guildConfig?.verificationLevelCommand || VerificationLevel.HIGH
    );
  }

  const verifyUrl = buildVerificationUrl(dashboardUrl, guildId, token);

  const embed = new EmbedBuilder()
    .setTitle(m.x8_secverif_click_title({}, { locale }))
    .setDescription(m.x8_secverif_click_desc({}, { locale }))
    .setColor(0x5865F2)
    .setTimestamp();

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setLabel(m.x8_secverif_open_button({}, { locale }))
      .setStyle(ButtonStyle.Link)
      .setURL(verifyUrl)
      .setEmoji('🔗'),
  );

  await interaction.reply({ embeds: [embed], components: [row], ephemeral: true });
}

export async function handleVerificationStaffAction(interaction: Interaction): Promise<void> {
  if (!interaction.isButton()) return;
  const locale = await getEffectiveLocale(interaction);

  const parts = interaction.customId.split(':');
  const action = parts[0];
  const userId1 = parts[1];
  const userId2 = parts[2];

  if (action === 'secverif_validate') {
    await altAccountService.linkAccounts({
      guildId: interaction.guildId!,
      user1Id: userId1,
      user2Id: userId2,
      type: LinkedAccountType.AUTOMATIC,
      status: LinkedAccountStatus.VALIDATED,
      reason: m.x8_secverif_validated_reason({}, { locale }),
      linkedByUserId: interaction.user.id,
    });

    await interaction.update({
      content: m.x8_secverif_linked_done({ userId1, userId2, staffId: interaction.user.id }, { locale }),
      embeds: [],
      components: [],
    });
  } else if (action === 'secverif_reject') {
    // Mark the verification as not a duplicate
    await prisma.securityVerification.updateMany({
      where: {
        guildId: interaction.guildId!,
        userId: userId1,
        duplicateUserId: userId2,
        status: VerificationStatus.FLAGGED,
      },
      data: {
        status: VerificationStatus.VERIFIED,
        duplicateDetected: false,
        duplicateUserId: null,
      },
    });

    // Grant verification role since it was a false positive
    const guildConfig = await prisma.guild.findUnique({
      where: { id: interaction.guildId! },
      select: { verificationRoleId: true },
    });

    if (guildConfig?.verificationRoleId) {
      const guild = interaction.guild;
      if (guild) {
        const member = await guild.members.fetch(userId1).catch(() => null);
        if (member && isAutoGrantableRoleId(guild, guildConfig.verificationRoleId)) {
          await member.roles.add(guildConfig.verificationRoleId).catch(() => null);
        }
      }
    }

    await interaction.update({
      content: m.x8_secverif_false_positive({ staffId: interaction.user.id }, { locale }),
      embeds: [],
      components: [],
    });
  }
}

export async function cleanupExpiredVerifications(): Promise<number> {
  const result = await prisma.securityVerification.updateMany({
    where: {
      status: VerificationStatus.PENDING,
      expiresAt: { lt: new Date() },
    },
    data: { status: VerificationStatus.EXPIRED },
  });
  return result.count;
}
