import { EmbedBuilder, ActionRowBuilder, ButtonBuilder, ButtonStyle } from 'discord.js';
import crypto from 'node:crypto';
import prisma from '../../utils/db.js';
import { VerificationStatus, VerificationLevel } from '@prisma/client';
import * as m from '../../lib/paraglide/messages.js';
import type { BotLocale } from '../../utils/i18n.js';

const VERIFICATION_TOKEN_EXPIRY_MS = 24 * 60 * 60 * 1000; // 24h

function generateVerificationToken(): string {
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
