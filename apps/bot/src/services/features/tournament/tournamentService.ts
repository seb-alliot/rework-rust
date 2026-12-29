import {
  LabelBuilder,
  ModalBuilder,
  TextInputBuilder,
  TextInputStyle,
  UserSelectMenuBuilder,
  type ButtonInteraction,
  type ModalSubmitInteraction,
} from 'discord.js';
import { Prisma } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { UserFacingError } from '../../../utils/userFacingError.js';
import { getDashboardUrl } from '../../../api/shared.js';
import * as m from '../../../lib/paraglide/messages.js';
import { getEffectiveLocale, resolveGuildLocale, type BotLocale } from '../../../utils/i18n.js';
import type { CustomFormStructure } from '../customFormService.js';
import {
  readTournamentSettings,
  type TournamentSettings,
} from './bracket.js';

export function tournamentPublicUrl(guildId: string, eventId: string) {
  return `${getDashboardUrl().replace(/\/$/, '')}/${guildId}/tournaments/${eventId}`;
}

/** Pourquoi on ne peut plus s'inscrire, ou null si c'est ouvert. */
export function registrationBlocker(
  event: { status: string; config: unknown },
  stats: { seeded: boolean; count: number },
  locale: BotLocale = 'fr',
): string | null {
  if (event.status === 'COMPLETED' || event.status === 'CANCELLED') return m.x6_tourn_reg_closed({}, { locale });
  if (stats.seeded) return m.x6_tourn_reg_started({}, { locale });
  const { maxEntries } = readTournamentSettings(event.config);
  if (maxEntries && stats.count >= maxEntries) return m.x6_tourn_full({ max: maxEntries }, { locale });
  return null;
}

export async function tournamentRegistrationBlocker(event: { id: string; status: string; config: unknown }, locale?: BotLocale) {
  const loc = locale ?? await resolveGuildLocale((event as { guildId?: string }).guildId);
  const [seeded, count] = await Promise.all([
    prisma.customEventRegistration.count({ where: { eventId: event.id, seed: { not: null } } }),
    prisma.customEventRegistration.count({ where: { eventId: event.id } }),
  ]);
  return registrationBlocker(event, { seeded: seeded > 0, count }, loc);
}

// ============================================================================
// DISCORD
// ============================================================================

/** Inscription d'une équipe : nom, coéquipiers choisis dans le serveur, et les premiers champs du formulaire lié. */
export function buildTeamModal(eventId: string, settings: TournamentSettings, form: CustomFormStructure | null, locale: BotLocale = 'fr') {
  const mates = settings.teamSize - 1;
  const modal = new ModalBuilder()
    .setCustomId(`tournament-team-modal:${eventId}`)
    .setTitle(m.x6_tourn_modal_title({}, { locale }));
  modal.addLabelComponents(
    new LabelBuilder()
      .setLabel(m.x6_tourn_modal_team_name({}, { locale }))
      .setTextInputComponent(new TextInputBuilder().setCustomId('team_name').setStyle(TextInputStyle.Short).setMinLength(2).setMaxLength(40).setRequired(true)),
    new LabelBuilder()
      .setLabel(mates === 1 ? m.x6_tourn_modal_mate({}, { locale }) : m.x6_tourn_modal_mates({ count: mates }, { locale }))
      .setUserSelectMenuComponent(new UserSelectMenuBuilder().setCustomId('team_members').setMinValues(mates).setMaxValues(mates).setRequired(true)),
  );
  // Discord accepte 5 composants : il en reste 3 pour le formulaire.
  const fields = (form?.fields ?? []).filter((f) => ['short_text', 'paragraph', 'email', 'number', 'date'].includes(f.type)).slice(0, 3);
  for (const field of fields) {
    const input = new TextInputBuilder()
      .setCustomId(field.id)
      .setStyle(field.type === 'paragraph' ? TextInputStyle.Paragraph : TextInputStyle.Short)
      .setRequired(field.required);
    if (field.description) input.setPlaceholder(field.description.slice(0, 100));
    modal.addLabelComponents(new LabelBuilder().setLabel(field.label.slice(0, 45)).setTextInputComponent(input));
  }
  return modal;
}

export async function showTournamentRegistration(interaction: ButtonInteraction, eventId: string) {
  const locale = await getEffectiveLocale(interaction);
  const event = await prisma.event.findUnique({ where: { id: eventId }, include: { customForm: true } });
  if (!event || event.type !== 'TOURNAMENT') return interaction.reply({ content: m.x6_tourn_not_found_x({}, { locale }), ephemeral: true });
  const blocker = await tournamentRegistrationBlocker(event, locale);
  if (blocker) return interaction.reply({ content: `❌ ${blocker}`, ephemeral: true });

  const { buildFormModal, formClosedMessage, handleDirectRegistration } = await import('../customFormService.js');
  const closed = event.customForm && await formClosedMessage(event.customForm, undefined, locale);
  if (closed) return interaction.reply({ content: closed, ephemeral: true });

  const settings = readTournamentSettings(event.config);
  if (settings.teamSize > 1) {
    return interaction.showModal(buildTeamModal(eventId, settings, (event.customForm?.structure ?? null) as CustomFormStructure | null, locale));
  }
  if (event.formId && event.customForm) {
    return interaction.showModal(buildFormModal(event.formId, eventId, event.customForm.structure as unknown as CustomFormStructure, locale));
  }
  return handleDirectRegistration(interaction, eventId);
}

export async function handleTournamentTeamModal(interaction: ModalSubmitInteraction, eventId: string) {
  const guildId = interaction.guildId!;
  const locale = await getEffectiveLocale(interaction);
  const captainId = interaction.user.id;
  const reply = (content: string) => interaction.reply({ content, ephemeral: true });

  const event = await prisma.event.findFirst({ where: { id: eventId, guildId, type: 'TOURNAMENT' } });
  if (!event) return reply(m.x6_tourn_not_found_x({}, { locale }));
  const blocker = await tournamentRegistrationBlocker(event, locale);
  if (blocker) return reply(`❌ ${blocker}`);

  const settings = readTournamentSettings(event.config);
  const teamName = interaction.fields.getTextInputValue('team_name').trim();
  const mates = [...(interaction.fields.getSelectedUsers('team_members')?.values() ?? [])];
  if (teamName.length < 2) return reply(m.x6_tourn_team_name_short({}, { locale }));
  if (mates.some((u) => u.bot)) return reply(m.x6_tourn_team_no_bot({}, { locale }));
  const mateIds = [...new Set(mates.map((u) => u.id))].filter((id) => id !== captainId);
  if (mateIds.length !== settings.teamSize - 1) {
    return reply(m.x6_tourn_team_mates_needed({ count: settings.teamSize - 1 }, { locale }));
  }

  const people = [captainId, ...mateIds];
  const existing = await prisma.customEventRegistration.findMany({
    where: { eventId, OR: [{ userId: { in: people } }, { teamMemberIds: { hasSome: people } }, { teamName: { equals: teamName, mode: 'insensitive' } }] },
    select: { teamName: true },
  });
  if (existing.some((r) => r.teamName?.toLowerCase() === teamName.toLowerCase())) return reply(m.x6_tourn_team_name_taken({}, { locale }));
  if (existing.length) return reply(m.x6_tourn_team_already_in({}, { locale }));

  const formData: Record<string, string> = {};
  for (const [id, component] of interaction.fields.fields) {
    if (id !== 'team_name' && 'value' in component && typeof component.value === 'string') formData[id] = component.value;
  }

  if (event.formId) {
    const { submitCustomForm } = await import('../customFormService.js');
    try {
      await submitCustomForm(event.formId, guildId, captainId, interaction.user.username, interaction.user.tag, { ...formData, team_name: teamName }, interaction.client, true);
    } catch (err) {
      // Formulaire fermé ou limite atteinte : on le dit, sans inscrire l'équipe.
      if (err instanceof UserFacingError) return reply(err.message);
      throw err;
    }
  }
  try {
    await prisma.customEventRegistration.create({
      data: {
        eventId,
        guildId,
        userId: captainId,
        username: interaction.user.username,
        userTag: interaction.user.tag,
        teamName,
        teamMemberIds: mateIds,
        formData: Object.keys(formData).length ? formData : Prisma.JsonNull,
      },
    });
  } catch (err) {
    if (err instanceof Prisma.PrismaClientKnownRequestError && err.code === 'P2002') return reply(m.x6_tourn_team_dup({}, { locale }));
    throw err;
  }
  return reply(m.x6_tourn_team_registered({ team: teamName, mates: mateIds.map((id) => `<@${id}>`).join(', ') }, { locale }));
}

