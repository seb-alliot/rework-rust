import { type AutoRejectRules } from '@kotbo/shared';
import { kotboEventBus } from '@kotbo/core';
import { type ButtonInteraction, type Client, EmbedBuilder } from 'discord.js';
import prisma from '../../utils/db.js';
import { notify } from '../notifications/notifyService.js';
import { logger } from '../../utils/logger.js';
import { getEffectiveLocale, resolveGuildLocale, type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { syncRecruitmentFormAvailability } from './recruitmentPanelService.js';

// ============================================================================
// FIELD DETECTION HELPERS
// ============================================================================

/** Questions ouvertes dispensees de la longueur minimale */
const PARAGRAPH_EXCEPTION_KEYWORDS = [
  'expérience de modération',
  'experience de moderation',
  'expérience de modération précédente',
  'rôle que vous occupiez',
  'role que vous occupiez',
  'responsabilités principales',
  'responsabilites principales',
];

/** Returns true if this field key is the exception field (moderation experience) */
function isExceptionField(key: string): boolean {
  const lower = key.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
  return PARAGRAPH_EXCEPTION_KEYWORDS.some(kw => {
    const normalizedKw = kw.normalize('NFD').replace(/[\u0300-\u036f]/g, '');
    return lower.includes(normalizedKw);
  });
}

/** Returns true if the field key looks like a "paragraph" question (open-ended long questions) */
function isParagraphField(key: string): boolean {
  const lower = key.toLowerCase();
  // Paragraph fields = long open text fields (not age, not yes/no, not username, not email, not micro)
  const shortFieldIndicators = [
    'âge', 'age', 'ans',
    'micro', 'microphone',
    'discord', 'pseudo', 'username', 'identifiant', "nom d'utilisateur",
    'email', 'mail',
    'prénom', 'prenom', 'nom',
    'horodateur', 'timestamp',
    'disponibilité', 'disponibilite',
    'combien de temps', 'heures par',
    'fuseau', 'timezone',
  ];
  return !shortFieldIndicators.some(ind => lower.includes(ind));
}

/** Extracts the age from the form data */
function extractAge(data: Record<string, unknown>): number | null {
  for (const [key, value] of Object.entries(data)) {
    const k = key.toLowerCase();
    if (k.includes('âge') || k.includes('age') || k.includes('ans')) {
      const val = String(value).trim();
      const num = parseInt(val, 10);
      if (!isNaN(num) && num > 0 && num < 120) return num;
    }
  }
  return null;
}

/** Checks if the user has a microphone */
function hasMicrophone(data: Record<string, unknown>): boolean | null {
  for (const [key, value] of Object.entries(data)) {
    const k = key.toLowerCase();
    if (k.includes('micro') || k.includes('microphone')) {
      const val = String(value).toLowerCase().trim();
      if (val === 'oui' || val === 'yes' || val === 'true' || val === '1') return true;
      if (val === 'non' || val === 'no' || val === 'false' || val === '0') return false;
      // Array format from Google Forms (["Oui"])
      if (Array.isArray(value)) {
        const first = String(value[0] || '').toLowerCase().trim();
        if (first === 'oui' || first === 'yes') return true;
        if (first === 'non' || first === 'no') return false;
      }
    }
  }
  return null;
}

// ============================================================================
// AUTO-REJECTION LOGIC
// ============================================================================

interface AutoRejectResult {
  rejected: boolean;
  reason: string;
}

export function checkAutoReject(data: Record<string, unknown>, rules: AutoRejectRules, locale: BotLocale): AutoRejectResult {
  if (!rules.enabled) return { rejected: false, reason: '' };

  const age = extractAge(data);
  if (age !== null && age < rules.minAge) {
    return { rejected: true, reason: m.recruit_auto_reject_age({ age, min: rules.minAge }, { locale }) };
  }

  if (rules.requireMic && hasMicrophone(data) === false) {
    return { rejected: true, reason: m.recruit_auto_reject_mic({}, { locale }) };
  }

  for (const [key, value] of Object.entries(data)) {
    if (isExceptionField(key)) continue;
    if (!isParagraphField(key)) continue;

    const text = Array.isArray(value) ? value.join(', ') : String(value || '');
    if (text.length < rules.minLength) {
      return {
        rejected: true,
        reason: m.recruit_auto_reject_length({ field: key, length: text.length, min: rules.minLength }, { locale }),
      };
    }
  }

  return { rejected: false, reason: '' };
}

// ============================================================================
// CRUD
// ============================================================================

export async function getCandidatures(guildId: string) {
  return await prisma.recruitmentCandidature.findMany({
    where: { guildId },
    orderBy: { createdAt: 'desc' },
  });
}

// ============================================================================
// REJECT  → Send DM with reason
// ============================================================================

/** Refus d'une candidature : sans compte Discord connu, aucun workflow n'a de candidat à viser. */
function publishRejection(guildId: string, candidatureId: string, userId: string | null, staffId: string | undefined, reason: string): void {
  if (!userId) return;
  kotboEventBus.publish('recruitment:rejected', {
    guildId,
    candidatureId,
    userId,
    staffId: staffId ?? null,
    reason,
    timestamp: Date.now(),
  });
}

export async function rejectCandidature(
  client: Client,
  guildId: string,
  candidatureId: string,
  reason?: string,
  processedByUserId?: string,
) {
  const candidature = await prisma.recruitmentCandidature.findUnique({ where: { id: candidatureId } });
  if (!candidature) throw new Error('Candidature introuvable');

  const discordGuild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);

  const result = await prisma.recruitmentCandidature.update({
    where: { id: candidatureId },
    data: {
      status: 'REJECTED',
      rejectionReason: reason || null,
      processedByUserId: processedByUserId || null,
    },
  });
  await syncRecruitmentFormAvailability(result.customFormId);
  publishRejection(guildId, candidatureId, candidature.discordId, processedByUserId, reason ?? '');

  if (candidature.discordId) {
    const locale = await resolveGuildLocale(guildId, discordGuild?.preferredLocale);
    await notify({
      guildId,
      userId: candidature.discordId,
      kind: 'recruitment.application_rejected',
      title: m.y2_rec_rejected_title({}, { locale }),
      message: reason
        ? m.y2_rec_rejected_reason({ guild: discordGuild?.name ?? guildId, reason }, { locale })
        : m.y2_rec_rejected_no_reason({ guild: discordGuild?.name ?? guildId }, { locale }),
      severity: 'ERROR',
      link: '/recruitment',
      actorId: processedByUserId,
    }).catch(() => null);
  }

  return result;
}

// ============================================================================
// CANDIDATURE HISTORY
// ============================================================================

/** Get full candidature history for a Discord user across all statuses */
export async function getCandidatureHistory(guildId: string, discordId: string) {
  return prisma.recruitmentCandidature.findMany({
    where: { guildId, discordId },
    orderBy: { createdAt: 'desc' },
  });
}

// ============================================================================
// FIELD LABEL RESOLUTION
// ============================================================================

/** Maps form field IDs to their human-readable question label, from the linked form's structure. */
async function getFormFieldLabelMap(candidature: { formId: string | null; customFormId: string | null }): Promise<Record<string, string>> {
  let structure: unknown = null;

  if (candidature.customFormId) {
    const form = await prisma.customForm.findUnique({ where: { id: candidature.customFormId }, select: { structure: true } });
    structure = form?.structure;
  } else if (candidature.formId) {
    const form = await prisma.recruitmentForm.findUnique({ where: { id: candidature.formId }, select: { structure: true } });
    structure = form?.structure;
  }

  const fields = (structure as { fields?: Array<{ id: string; label: string }> } | null)?.fields;
  if (!fields?.length) return {};
  return Object.fromEntries(fields.map((f) => [f.id, f.label]));
}

// ============================================================================
// TICKET BUTTON HANDLERS
// ============================================================================

/**
 * Gère les boutons `recruit:*` des tickets de recrutement créés avant la
 * migration vers le système de tickets générique. Les nouveaux entretiens
 * utilisent les boutons `ticket:*` (voir `approveCandidature`), gérés par
 * `handleTicketButton`.
 */
export async function handleRecruitmentButton(
  client: Client,
  customId: string,
  interaction: ButtonInteraction,
) {
  const parts = customId.split(':');
  const action = parts[1]; // claim, info, close, delete
  const candidatureId = parts[2];

  if (!candidatureId) return;

  const locale = await getEffectiveLocale(interaction);
  const candidature = await prisma.recruitmentCandidature.findUnique({ where: { id: candidatureId } });
  if (!candidature) {
    await interaction.reply({ content: m.y2_rec_not_found({}, { locale }), ephemeral: true });
    return;
  }

  if (action === 'claim') {
    const embed = new EmbedBuilder()
      .setColor(0x57f287)
      .setDescription(m.y2_rec_claimed({ userId: interaction.user.id }, { locale }))
      .setTimestamp();
    await interaction.reply({ embeds: [embed] });
  }

  else if (action === 'info') {
    const data = candidature.data as Record<string, unknown>;
    const labelMap = await getFormFieldLabelMap(candidature);
    const fields = Object.entries(data)
      .filter(([, v]) => v !== null && v !== undefined && String(v).length > 0)
      .slice(0, 25)
      .map(([k, v]) => ({
        name: (labelMap[k] || k).slice(0, 256),
        value: String(Array.isArray(v) ? v.join(', ') : v).slice(0, 1024),
        inline: String(v).length < 60,
      }));

    const embed = new EmbedBuilder()
      .setColor(0x5865f2)
      .setTitle(m.y2_rec_info_title({ user: candidature.username || m.y2_rec_candidate({}, { locale }) }, { locale }))
      .addFields(fields)
      .setFooter({ text: m.y2_rec_info_footer({ id: candidatureId }, { locale }) })
      .setTimestamp();

    await interaction.reply({ embeds: [embed], ephemeral: true });
  }

  else if (action === 'close') {
    const channel = interaction.channel;
    // Les salons de MP et les fils n'ont pas de surcharges de permissions.
    if (channel && 'permissionOverwrites' in channel && candidature.discordId) {
      // Remove candidate's view access
      await channel.permissionOverwrites.edit(candidature.discordId, {
        ViewChannel: false,
      }).catch(() => null);
    }

    const embed = new EmbedBuilder()
      .setColor(0xfee75c)
      .setDescription(m.y2_rec_closed({ userId: interaction.user.id }, { locale }))
      .setTimestamp();

    await interaction.reply({ embeds: [embed] });
  }

  else if (action === 'delete') {
    const embed = new EmbedBuilder()
      .setColor(0xed4245)
      .setDescription(m.y2_rec_deleting({}, { locale }));

    await interaction.reply({ embeds: [embed] });

    setTimeout(async () => {
      try {
        await interaction.channel?.delete().catch(() => null);
      } catch (err) {
        logger.warn('Recruitment', `Erreur suppression ticket: ${err}`);
      }
    }, 5000);
  }
}
