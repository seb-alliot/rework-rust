import { staffOnly } from '../services/staff/staffScope.js';
import { resolveTeamGuildId } from '../services/staff/teamGuild.js';
import { type Interaction, type Client, ActionRowBuilder, ButtonBuilder, ButtonStyle, EmbedBuilder, ModalSubmitInteraction, MessageFlags, type AnySelectMenuInteraction, PermissionFlagsBits, type GuildMember, TextInputBuilder, TextInputStyle, ModalBuilder, LabelBuilder, StringSelectMenuBuilder } from 'discord.js';
import prisma from '../utils/db.js';
import { getCachedGuild } from '../utils/cache.js';
import { logger } from '../utils/logger.js';
import { COLORS, truncate } from '../utils/embeds.js';
import { handleConfigChannelSelect, handleConfigModal, handleConfigSelectMenu } from './configHandler.js';
import { handleSetupInteraction } from '../panels/setupPanel.js';
import { parseEventQuizRoute, parseEventResultRoute } from './interactionRoutes.js';
import { handleQuizInteraction, buildEventResultsView, getEventStats } from '../services/features/eventService.js';
import { handleRecruitmentButton } from '../services/staff/recruitmentService.js';
import { getEffectiveLocale, getLocale, resolveGuildLocale } from '../utils/i18n.js';
import * as gvwMessages from '../lib/paraglide/messages.js';
import type { ActionInteraction } from '../utils/actionMenu.js';
import { TOURNEY_PREFIX, handleTourneyInteraction } from '../services/features/tournaments/tournamentsService.js';
import { handleTourneyReport, isTourneyReportId } from '../services/features/tournaments/tournamentReport.js';
import { handleTourneyTeam, isTourneyTeamId } from '../services/features/tournaments/tournamentTeams.js';
import { ADVENT_OPEN_PREFIX, EGG_CLAIM_PREFIX, handleAdventOpen, handleEggClaim } from '../services/features/seasonalEventService.js';
import { checkInMeeting } from '../services/staff/staffLeadershipService.js';
import { notifyMany } from '../services/notifications/notifyService.js';
import { handleDCInteraction } from '../services/moderation/dcDetectionService.js';
import { handleVerifyButtonClick, handleVerificationStaffAction } from '../services/moderation/securityVerificationService.js';
import { APPROVAL_PREFIX, decideApproval } from '../api/mcp/staffApproval.js';
import { FEEDBACK_BUTTON_PREFIX, GOODBYE_PREFIX, handleFeedbackButton, openGoodbyeForm, submitGoodbyeForm } from '../services/system/feedbackService.js';

async function canModerate(member: GuildMember | null, guildId: string): Promise<boolean> {
  if (!member) return false;
  if (member.permissions.has(PermissionFlagsBits.Administrator)) return true;

  const guild = await getCachedGuild(guildId);
  if (guild?.moderatorRoleId && member.roles.cache.has(guild.moderatorRoleId)) {
    return true;
  }

  return false;
}

async function resolveGuildMemberByUserId(interaction: Interaction, userId: string): Promise<GuildMember | null> {
  const guild = interaction.guild;
  if (!guild) return null;
  return guild.members.fetch(userId).catch(() => null);
}

/** Actions présentes en bouton comme dans le menu « ... ». Vrai si l'identifiant a été pris en charge. */
async function routeSharedAction(interaction: ActionInteraction): Promise<boolean> {
  const { customId } = interaction;
  if (customId.startsWith('bet:')) {
    const { handleBetButton } = await import('../services/community/clanBetService.js');
    await handleBetButton(interaction);
    return true;
  }
  if (isTourneyReportId(customId)) {
    await handleTourneyReport(interaction);
    return true;
  }
  if (isTourneyTeamId(customId)) {
    await handleTourneyTeam(interaction);
    return true;
  }
  if (customId.startsWith(TOURNEY_PREFIX)) {
    await handleTourneyInteraction(interaction);
    return true;
  }
  if (customId.startsWith('appeal:')) {
    const { handleAppealButton } = await import('../services/moderation/banAppealService.js');
    await handleAppealButton(interaction.client, customId, interaction);
    return true;
  }
  return false;
}

export async function handleButton(interaction: Interaction, client: Client): Promise<void> {
  if (interaction.isMenuActionItem()) {
    await routeSharedAction(interaction);
    return;
  }
  if (!interaction.isButton()) return;

  const { customId, guildId, user } = interaction;

  // ── « Supprimer le message » posé sur les MP du bot (voir utils/patchV2.ts) ──
  if (customId === 'dm_delete') {
    await interaction.deferUpdate();
    // Passe par le webhook d'interaction : marche même si le salon MP n'est pas en cache.
    await interaction.deleteReply();
    return;
  }

  if (customId.startsWith(GOODBYE_PREFIX)) {
    await openGoodbyeForm(interaction);
    return;
  }

  // ── Retours du dashboard : prise en charge depuis le MP des admins ──
  if (customId.startsWith(FEEDBACK_BUTTON_PREFIX)) {
    await handleFeedbackButton(interaction);
    return;
  }

  // ── Approbation staff d'une action critique demandée par l'agent MCP ──
  // Seul un administrateur du serveur décide ; la décision est lue plus tard par `consumeApproval`.
  if (customId.startsWith(APPROVAL_PREFIX)) {
    const [, verdict, requestId] = customId.split(':');
    const canDecide = Boolean(guildId)
      && (interaction.memberPermissions?.has(PermissionFlagsBits.Administrator) || interaction.memberPermissions?.has(PermissionFlagsBits.ManageGuild));
    const locale = await getEffectiveLocale(interaction);
    if (!guildId || !canDecide || (verdict !== 'ok' && verdict !== 'no') || !requestId) {
      await interaction.reply({ content: gvwMessages.x2_ih_approval_admin_only({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }
    const decided = await decideApproval(guildId, requestId, verdict === 'ok', user.id);
    if (!decided) {
      await interaction.reply({ content: gvwMessages.x2_ih_approval_already_decided({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }
    await interaction.update({
      content: verdict === 'ok'
        ? gvwMessages.x2_ih_approval_approved_by({ userId: user.id }, { locale })
        : gvwMessages.x2_ih_approval_rejected_by({ userId: user.id }, { locale }),
      components: [],
    });
    return;
  }

  if (customId.startsWith('help_')) {
    const { handleHelpInteraction } = await import('../commands/utility/help.js');
    await handleHelpInteraction(interaction);
    return;
  }

  // ── Relances aux administrateurs : « Ne plus recevoir ces rappels » ──
  // Le bouton vit dans un message privé envoyé au payeur ou au propriétaire ;
  // il coupe les relances pour le serveur qu'il nomme.
  if (customId.startsWith('lifecycle:optout:')) {
    const targetGuildId = customId.slice('lifecycle:optout:'.length);
    if (!/^\d{17,20}$/.test(targetGuildId)) return;
    const { disableLifecycleReminders } = await import('../services/core/adminLifecycleService.js');
    await disableLifecycleReminders(targetGuildId).catch((error) => {
      logger.warn('LifecycleReminders', `Désactivation impossible pour ${targetGuildId}: ${String(error)}`);
    });
    const locale = await resolveGuildLocale(targetGuildId);
    const guildName = client.guilds.cache.get(targetGuildId)?.name ?? targetGuildId;
    await interaction.reply({
      content: gvwMessages.lcr_optout_done({ guild: guildName }, { locale }),
      flags: [MessageFlags.Ephemeral],
    });
    return;
  }

  // ── Notifications en MP : « Ne plus recevoir ce type » (notif:mute:<famille>)
  if (customId.startsWith('notif:mute:')) {
    const category = customId.slice('notif:mute:'.length);
    const { isNotificationCategory } = await import('@kotbo/contracts');
    if (!isNotificationCategory(category)) return;
    const { muteCategoryDm, categoryLabel } = await import('../services/notifications/notifyService.js');
    await muteCategoryDm(user.id, category).catch((error) => {
      logger.warn('Notification', `Coupure impossible pour ${user.id}/${category}: ${String(error)}`);
    });
    const locale = getLocale(interaction);
    await interaction.reply({
      content: gvwMessages.ntf_mute_done({ category: categoryLabel(category, locale) }, { locale }),
      flags: [MessageFlags.Ephemeral],
    });
    return;
  }

  // ── Confidentialité : reprise du suivi de présence après /opt-out presence
  if (customId === 'optout:presence:resume') {
    const { handleOptOutPresenceResume } = await import('../commands/utility/optout.js');
    await handleOptOutPresenceResume(interaction);
    return;
  }

  // ── Outils de modération : service, rôles du staff
  if (customId.startsWith('modtools:')) {
    if (!interaction.inCachedGuild()) return;
    const [, tool, arg] = customId.split(':');
    if (tool === 'duty' && (arg === 'on' || arg === 'off')) {
      const { handleDutyButton } = await import('../commands/moderation/duty.js');
      await handleDutyButton(interaction, arg === 'on');
    } else if (tool === 'role' && /^\d{15,25}$/.test(arg ?? '')) {
      const { handleRolePanelButton } = await import('../commands/moderation/staffPanel.js');
      await handleRolePanelButton(interaction, arg);
    }
    return;
  }

  // ── Simulateur de modération : sim:<sessionId>:<stepIndex>:<action>[:<minutes>]
  if (customId.startsWith('sim:')) {
    const [, sessionId, stepIndexRaw, action, minutesRaw] = customId.split(':');
    const { recordAnswer, SimulationError } = await import('../services/staff/simulationService.js');

    try {
      const result = await recordAnswer(
        sessionId,
        Number.parseInt(stepIndexRaw, 10),
        user.id,
        action as never,
        minutesRaw ? Number.parseInt(minutesRaw, 10) : undefined,
      );

      // Une étape déjà traitée ou une session close ne mérite qu'un accusé discret
      await interaction.reply({
        content: result
          ? `${result.correct ? '✅' : '📝'} ${result.reason}`
          : gvwMessages.x2_ih_sim_step_done({}, { locale: await getEffectiveLocale(interaction) }),
        flags: [MessageFlags.Ephemeral],
      });
    } catch (err) {
      await interaction.reply({
        content: err instanceof SimulationError
          ? `❌ ${err.message}`
          : gvwMessages.x2_ih_sim_record_error({}, { locale: await getEffectiveLocale(interaction) }),
        flags: [MessageFlags.Ephemeral],
      });
    }
    return;
  }

  // ── Paris, tournois, appels ──
  if (await routeSharedAction(interaction)) return;

  // ── Événements saisonniers : case de l'avent, œuf à ramasser ────────
  if (customId.startsWith(ADVENT_OPEN_PREFIX)) {
    await handleAdventOpen(interaction, customId.slice(ADVENT_OPEN_PREFIX.length));
    return;
  }
  if (customId.startsWith(EGG_CLAIM_PREFIX)) {
    await handleEggClaim(interaction, customId.slice(EGG_CLAIM_PREFIX.length));
    return;
  }

  // ── Sondage interserveur des annonces globales ──────────────────────
  if (customId.startsWith('bcpoll:')) {
    const { handleBroadcastPollVote } = await import('../services/system/broadcastService.js');
    await handleBroadcastPollVote(interaction);
    return;
  }

  // ── Demande d'avis des annonces globales : le bouton ouvre le formulaire ──
  if (customId.startsWith('bcfb:')) {
    const { handleBroadcastFeedbackButton } = await import('../services/system/broadcastService.js');
    await handleBroadcastFeedbackButton(interaction);
    return;
  }

  if (customId.startsWith('qotd:')) {
    const { handleDailyQuestionButton } = await import('../services/features/dailyQuestionService.js');
    await handleDailyQuestionButton(interaction);
    return;
  }

  // Recruitment ticket buttons
  if (customId.startsWith('recruit:')) {
    await handleRecruitmentButton(client, customId, interaction);
    return;
  }

  // Staff server lifecycle buttons (offboarding kick/keep)
  if (customId.startsWith('staffserver:')) {
    const { handleStaffServerButton } = await import('../services/staff/staffServerService.js');
    await handleStaffServerButton(client, customId, interaction);
    return;
  }

  if (customId.startsWith('funriddle:')) {
    const { handleRiddleButton } = await import('../services/features/riddleInteractions.js');
    await handleRiddleButton(interaction);
    return;
  }

  // Cellule de suivi : message permanent (écrire, ressources).
  if (customId.startsWith('wellbeing:open:') || customId === 'wellbeing:resources') {
    const { handleWellbeingPanelButton } = await import('../commands/utility/wellbeing.js');
    await handleWellbeingPanelButton(interaction);
    return;
  }

  // Convocations : créneaux, disponibilité, décision du staff, clôture
  if (customId.startsWith('absence:decide:') && interaction.isButton()) {
    const { handleAbsenceDecisionButton } = await import('../services/staff/staffLeadershipService.js');
    await handleAbsenceDecisionButton(interaction);
    return;
  }

  // L'Archipel (/archipelago) - navigation, îles, classement
  if (customId.startsWith('arc:')) {
    const { handleArchipelagoButton } = await import('../services/features/archipelago/archipelagoPanel.js');
    await handleArchipelagoButton(interaction);
    return;
  }

  // Hôtel des ventes (/market) - étal, fiche d'annonce, achat, retrait, mise en vente
  if (customId.startsWith('mkt:')) {
    const { handleMarketButton } = await import('../services/economy/marketplacePanel.js');
    await handleMarketButton(client, customId, interaction);
    return;
  }

  // Regulation acceptance button
  if (customId === 'regulation_accept') {
    const locale = await getEffectiveLocale(interaction);
    if (!guildId) {
      await interaction.reply({ content: gvwMessages.x2_ih_not_in_server({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }

    await interaction.deferReply({ flags: [MessageFlags.Ephemeral] });

    try {
      const guild = await prisma.guild.findUnique({
        where: { id: guildId },
        select: { regulationRoleId: true },
      });

      const discordGuild = interaction.guild;
      if (!discordGuild) {
        await interaction.editReply({ content: gvwMessages.x2_ih_reg_guild_missing({}, { locale }) });
        return;
      }

      const member = await discordGuild.members.fetch(user.id).catch(() => null);
      if (!member) {
        await interaction.editReply({ content: gvwMessages.x2_ih_reg_member_missing({}, { locale }) });
        return;
      }

      const roleId = guild?.regulationRoleId;
      let role = roleId ? discordGuild.roles.cache.get(roleId) : null;

      if (!role) {
        // Find existing "Vérifié" role or create it
        const verifiedRoleName = gvwMessages.x2_ih_reg_role_name({}, { locale });
        role = discordGuild.roles.cache.find((r) => r.name === verifiedRoleName) ?? null;
        if (!role) {
          try {
            role = await discordGuild.roles.create({
              name: verifiedRoleName,
              reason: gvwMessages.x2_ih_reg_role_reason({}, { locale }),
            });
          } catch (err) {
            logger.error('RegulationButton', `Impossible de créer le rôle 'Vérifié' :`, err);
            await interaction.editReply({ content: gvwMessages.x2_ih_reg_role_create_failed({}, { locale }) });
            return;
          }
        }

        // Update database with the new or found role ID
        await prisma.guild.update({
          where: { id: guildId },
          data: { regulationRoleId: role.id },
        });
      }

      if (member.roles.cache.has(role.id)) {
        await interaction.editReply({ content: gvwMessages.x2_ih_reg_already({}, { locale }) });
        return;
      }

      await member.roles.add(role, gvwMessages.x2_ih_reg_accept_reason({}, { locale })).catch((err) => {
        logger.error('RegulationButton', `Impossible d'attribuer le rôle de vérification :`, err);
        throw err;
      });

      await interaction.editReply({ content: gvwMessages.x2_ih_reg_accepted({}, { locale }) });
    } catch (err) {
      logger.error('RegulationButton', `Erreur lors de l'acceptation du règlement :`, err);
      await interaction.editReply({ content: gvwMessages.x2_ih_reg_assign_error({}, { locale }) });
    }
    return;
  }

  // ── Automod des tags : boutons de l'alerte de vague ──────────────────
  // Les permissions (Bannir / Exclure temporairement) sont vérifiées par le handler.
  if (customId.startsWith('tagwave:') && interaction.isButton() && interaction.inCachedGuild()) {
    const { handleTagWaveButton } = await import('../services/moderation/tagAutomod/tagAutomodService.js');
    await handleTagWaveButton(interaction);
    return;
  }

  // ── Ban Hygiene (comptes supprimés) ──────────────────────────────────
  if (customId.startsWith('banhygiene:')) {
    const member = await resolveGuildMemberByUserId(interaction, user.id);
    if (!(await canModerate(member, guildId!))) {
      await interaction.reply({ content: gvwMessages.x2_ih_no_permission({}, { locale: await getEffectiveLocale(interaction) }), flags: [MessageFlags.Ephemeral] });
      return;
    }
    const { handleBanHygieneButton } = await import('../services/moderation/banHygieneService.js');
    await handleBanHygieneButton(interaction);
    return;
  }

  // ── Security Verification Buttons ────────────────────────────────────
  if (customId.startsWith('secverif_start_')) {
    const DASHBOARD_URL = process.env.DASHBOARD_URL || 'http://localhost:5173';
    await handleVerifyButtonClick(interaction, DASHBOARD_URL);
    return;
  }

  if (customId.startsWith('secverif_validate:') || customId.startsWith('secverif_reject:')) {
    const member = await resolveGuildMemberByUserId(interaction, user.id);
    if (!(await canModerate(member, guildId!))) {
      await interaction.reply({ content: gvwMessages.x2_ih_no_permission({}, { locale: await getEffectiveLocale(interaction) }), flags: [MessageFlags.Ephemeral] });
      return;
    }
    await handleVerificationStaffAction(interaction);
    return;
  }

  // ── Warn-Threshold Verification Trigger (NOTIFY_STAFF mode) ──────────
  if (customId.startsWith('verif_threshold_trigger:')) {
    const locale = await getEffectiveLocale(interaction);
    const member = await resolveGuildMemberByUserId(interaction, user.id);
    if (!(await canModerate(member, guildId!))) {
      await interaction.reply({ content: gvwMessages.x2_ih_verif_no_permission({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }
    const targetUserId = customId.split(':')[1];
    if (!targetUserId) return;
    await interaction.deferReply({ flags: [MessageFlags.Ephemeral] });
    try {
      const targetUser = await interaction.client.users.fetch(targetUserId).catch(() => null);
      if (!targetUser) {
        await interaction.editReply({ content: gvwMessages.x2_ih_verif_user_missing({}, { locale }) });
        return;
      }
      const targetMember = guildId ? await interaction.guild?.members.fetch(targetUserId).catch(() => null) ?? null : null;
      // Force-trigger the full auto path regardless of mode so staff can manually initiate
      const { createVerificationSession, buildVerificationUrl, buildVerificationEmbed } = await import('../services/moderation/securityVerificationService.js');
      const { getDashboardUrl } = await import('../api/shared.js');
      const { queueAuditLog } = await import('../utils/auditLogger.js');
      const guildConfig = await prisma.guild.findUnique({
        where: { id: guildId! },
        select: {
          verificationEmbedTitle: true,
          verificationEmbedDesc: true,
          verificationEmbedColor: true,
          verificationLevelCommand: true,
          verificationWarnReason: true,
        },
      });
      const dashboardUrl = getDashboardUrl();
      const token = await createVerificationSession(guildId!, targetUserId, guildConfig?.verificationLevelCommand || 'HIGH');
      const verifyUrl = buildVerificationUrl(dashboardUrl, guildId!, token);
      const { embed, row } = buildVerificationEmbed(
        interaction.guild?.name ?? gvwMessages.x2_ih_verif_server_fallback({}, { locale }),
        guildConfig?.verificationEmbedTitle ?? gvwMessages.x2_ih_verif_default_title({}, { locale }),
        guildConfig?.verificationEmbedDesc ?? gvwMessages.x2_ih_verif_default_desc({}, { locale }),
        guildConfig?.verificationEmbedColor ?? '#5865F2',
        verifyUrl,
      );
      const reason = guildConfig?.verificationWarnReason ?? gvwMessages.x2_ih_verif_default_reason({}, { locale });
      embed.addFields({ name: gvwMessages.x2_ih_verif_reason_field({}, { locale }), value: reason });

      // Timeout the member
      const TIMEOUT_MS = 28 * 24 * 60 * 60 * 1000;
      let timeoutOk = false;
      if (targetMember?.moderatable) {
        await targetMember.timeout(TIMEOUT_MS, gvwMessages.x2_ih_verif_timeout_reason({ tag: user.tag }, { locale })).then(() => { timeoutOk = true; }).catch(() => {});
      }
      let dmSent = false;
      try {
        await targetUser.send({ embeds: [embed], components: [row] });
        dmSent = true;
      } catch {}

      queueAuditLog({
        guildId: guildId!,
        user: `${user.tag} (${user.id})`,
        action: 'Vérification forcée via seuil warns (staff)',
        context: `${targetUser.tag} (${targetUser.id})`,
        module: 'Vérification',
        eventType: 'Manuel',
        details: `Lancée depuis le bouton de notification staff. Timeout: ${timeoutOk ? 'Oui' : 'Non'}. DM: ${dmSent ? 'Oui' : 'Non'}.`,
      });

      // Remove the button from the original message
      await interaction.message?.edit({ components: [] }).catch(() => {});

      await interaction.editReply({
        content: `${gvwMessages.x2_ih_verif_started({ userId: targetUserId }, { locale })}\n${!timeoutOk ? gvwMessages.x2_ih_verif_no_timeout({}, { locale }) : ''}\n${!dmSent ? gvwMessages.x2_ih_verif_no_dm({}, { locale }) : ''}`.trim(),
      });
    } catch (err) {
      logger.error('InteractionHandler', 'Erreur verif_threshold_trigger:', err);
      await interaction.editReply({ content: gvwMessages.x2_ih_generic_error({}, { locale }) });
    }
    return;
  }

  // ── Double Account Buttons ───────────────────────────────────────────
  if (customId.startsWith('dc_')) {
    const member = await resolveGuildMemberByUserId(interaction, user.id);
    if (!(await canModerate(member, guildId!))) {
      await interaction.reply({ content: gvwMessages.x2_ih_dc_no_permission({}, { locale: await getEffectiveLocale(interaction) }), flags: [MessageFlags.Ephemeral] });
      return;
    }

    await handleDCInteraction(interaction);
    return;
  }

  if (customId.startsWith('meeting_rsvp:')) {
    const parts = customId.split(':');
    const meetingId = parts[1];
    const status = parts[2] as 'PRESENT' | 'ABSENT' | 'EXCUSED'; // issu du customId

    if (!status || !meetingId) return;

    const locale = await getEffectiveLocale(interaction);
    if (!guildId) {
      await interaction.reply({ content: gvwMessages.x2_ih_not_in_server({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }

    const staffMember = await prisma.staffMember.findFirst({
      where: { guildId: await resolveTeamGuildId(client, guildId), userId: user.id },
    });

    if (!staffMember) {
      await interaction.reply({
        content: gvwMessages.x2_ih_meeting_not_staff({}, { locale }),
        flags: [MessageFlags.Ephemeral],
      });
      return;
    }

    // Cas "S'excuser" -> On demande une raison via Modal
    if (status === 'EXCUSED') {
      const modal = new ModalBuilder()
        .setCustomId(`meeting_excuse_modal:${meetingId}`)
        .setTitle(gvwMessages.x2_ih_meeting_excuse_title({}, { locale }));

      const reasonInput = new TextInputBuilder()
        .setCustomId('excuse_reason')
        .setStyle(TextInputStyle.Paragraph)
        .setPlaceholder(gvwMessages.x2_ih_meeting_excuse_placeholder({}, { locale }))
        .setRequired(true)
        .setMaxLength(500);

      const row = new LabelBuilder().setLabel(gvwMessages.x2_ih_meeting_excuse_label({}, { locale })).setTextInputComponent(reasonInput);
      modal.addLabelComponents(row);

      await interaction.showModal(modal);
      return;
    }

    try {
      const labels: Record<string, string> = {
        PRESENT: gvwMessages.x2_ih_meeting_present({}, { locale }),
        ABSENT: gvwMessages.x2_ih_meeting_absent({}, { locale })
      };

      await checkInMeeting(client, meetingId, staffMember.id, status);

      let response: string = gvwMessages.x2_ih_meeting_status({ status: labels[status] || status }, { locale });
      if (status === 'ABSENT') {
        response += gvwMessages.x2_ih_meeting_auto_absence({}, { locale });
      }

      await interaction.reply({
        content: response,
        flags: [MessageFlags.Ephemeral],
      });
    } catch (error) {
      logger.error('Handler', `Error during meeting RSVP: ${error}`);
      await interaction.reply({
        content: gvwMessages.x2_ih_meeting_record_error({}, { locale }),
        flags: [MessageFlags.Ephemeral],
      });
    }
    return;
  }

  if (customId.startsWith('event-custom-register:')) {
    const eventId = customId.split(':')[1];
    if (eventId) {
      const { handleCustomEventRegisterButton } = await import('../services/features/eventService.js');
      await handleCustomEventRegisterButton(interaction, eventId);
    }
    return;
  }

  if (customId.startsWith('event-team-invite:')) {
    const [, verdict, registrationId] = customId.split(':');
    if (registrationId) {
      const { handleTeamInvite } = await import('../services/features/customEventTeams.js');
      await handleTeamInvite(interaction, verdict === 'yes', registrationId);
    }
    return;
  }

  if (customId.startsWith('event-custom-unregister:')) {
    const eventId = customId.split(':')[1];
    if (eventId) {
      const { handleCustomEventUnregisterButton } = await import('../services/features/customEventRegistration.js');
      await handleCustomEventUnregisterButton(interaction, eventId);
    }
    return;
  }

  if (customId.startsWith('event-ctf-submit-flag-btn:')) {
    const eventId = customId.split(':')[1];
    if (!eventId) return;

    const modal = new ModalBuilder()
      .setCustomId(`modal:event-ctf-submit-flag:${eventId}`)
      .setTitle('🚩 Soumettre un Flag');

    const flagInput = new TextInputBuilder()
      .setCustomId('ctf_flag_input')
      .setStyle(TextInputStyle.Short)
      .setPlaceholder('FLAG{...}')
      .setRequired(true);

    modal.addLabelComponents(new LabelBuilder().setLabel('Flag').setTextInputComponent(flagInput));
    await interaction.showModal(modal);
    return;
  }

  if (customId.startsWith('event-ctf-progress-btn:')) {
    const eventId = customId.split(':')[1];
    if (!eventId) return;

    const { buildCtfParticipantProgress } = await import('../services/features/eventService.js');
    await buildCtfParticipantProgress(interaction, eventId);
    return;
  }

  if (customId.startsWith('event-ctf-leaderboard-btn:')) {
    const eventId = customId.split(':')[1];
    if (!eventId) return;

    const { buildCtfLeaderboard } = await import('../services/features/eventService.js');
    await buildCtfLeaderboard(interaction, eventId);
    return;
  }

  const eventRoute = parseEventQuizRoute(customId);
  if (eventRoute && eventRoute.optionIndex !== undefined) {
    await handleQuizInteraction(interaction, eventRoute.questionId, eventRoute.optionIndex);
    return;
  }

  const resultRoute = parseEventResultRoute(customId);
  if (resultRoute) {
    const results = await buildEventResultsView(interaction, resultRoute.eventId, resultRoute.page);
    await interaction.update(results);
    return;
  }

  if (customId.startsWith('event-stats:')) {
    const parts = customId.split(':');
    const eventId = parts[1];
    const locale = await getEffectiveLocale(interaction);
    if (!eventId) {
      await interaction.reply({ content: gvwMessages.x2_ih_event_not_found({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }

    try {
      const stats = await getEventStats(eventId);
      if (!stats) {
        await interaction.reply({ content: gvwMessages.x2_ih_event_no_stats({}, { locale }), flags: [MessageFlags.Ephemeral] });
        return;
      }

      const embed = new EmbedBuilder()
        .setTitle(gvwMessages.x2_ih_event_stats_title({}, { locale }))
        .setDescription(stats.questionText ? truncate(stats.questionText, 200) : gvwMessages.x2_ih_event_distribution({}, { locale }))
        .setColor(COLORS.info)
        .setTimestamp();

      const distribution = stats.distribution || {};
      const total = Object.values(distribution).reduce((s: number, v) => s + (Number(v) || 0), 0);

      (Object.keys(distribution) || []).forEach((k) => {
        const idx = parseInt(k, 10);
        const label = (stats.options && stats.options[idx]) ? stats.options[idx] : gvwMessages.x2_ih_event_option({ n: idx + 1 }, { locale });
        const count = distribution[idx] ?? 0;
        embed.addFields({ name: `${label}`, value: gvwMessages.x2_ih_event_votes({ count }, { locale }), inline: true });
      });

      embed.addFields({ name: gvwMessages.x2_ih_event_total({}, { locale }), value: `${total}`, inline: true });

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder().setCustomId(`event-result-page:${eventId}:0`).setLabel(gvwMessages.x2_ih_event_details({}, { locale })).setStyle(ButtonStyle.Secondary)
      );

      await interaction.reply({ embeds: [embed], components: [row], flags: [MessageFlags.Ephemeral] });
    } catch (err) {
      logger.error('Handler', 'Error showing event stats:', err);
      await interaction.reply({ content: gvwMessages.x2_ih_event_stats_error({}, { locale }), flags: [MessageFlags.Ephemeral] });
    }

    return;
  }

  if (customId === 'event-result-back') {
    const locale = await getEffectiveLocale(interaction);
    const events = await prisma.event.findMany({
      where: {
        guildId: guildId!,
        participants: { some: { userId: interaction.user.id } }
      },
      orderBy: { createdAt: 'desc' },
      take: 25
    });

    const embed = new EmbedBuilder()
      .setTitle(gvwMessages.x2_ih_quiz_results_title({}, { locale }))
      .setDescription(gvwMessages.x2_ih_quiz_results_desc({}, { locale }))
      .setColor(COLORS.info);

    const select = new StringSelectMenuBuilder()
      .setCustomId('event-result-select')
      .setPlaceholder(gvwMessages.x2_ih_quiz_results_placeholder({}, { locale }))
      .addOptions(events.map(e => ({
        label: e.title.substring(0, 100),
        value: e.id,
        description: gvwMessages.x2_ih_quiz_results_date({ date: e.createdAt.toLocaleDateString(locale === 'fr' ? 'fr-FR' : 'en-US') }, { locale })
      })));

    const row = new ActionRowBuilder<StringSelectMenuBuilder>().addComponents(select);
    await interaction.update({ embeds: [embed], components: [row] });
    return;
  }

  if (!guildId) return;

  if (customId.startsWith('setup:')) {
    await handleSetupInteraction(client, guildId, interaction);
    return;
  }

}

export async function handleSelectMenu(interaction: AnySelectMenuInteraction, client: Client): Promise<void> {
  const { customId, guildId } = interaction;

  if (customId.startsWith('help_')) {
    const { handleHelpInteraction } = await import('../commands/utility/help.js');
    await handleHelpInteraction(interaction);
    return;
  }

  if (customId.startsWith('appeal_item:') && interaction.isStringSelectMenu()) {
    const { handleAppealItemSelect } = await import('../services/moderation/banAppealService.js');
    await handleAppealItemSelect(client, customId, interaction);
    return;
  }

  if (!guildId) return;

  // Tournois : choix du match et des places lors d'une saisie par le staff
  if (isTourneyReportId(customId) && interaction.isStringSelectMenu()) {
    await handleTourneyReport(interaction);
    return;
  }

  // Hub des menus contextuels (clic droit → « ⚡ Actions Kotbo »)
  if (customId.startsWith('ctxhub:') && interaction.isStringSelectMenu()) {
    const { handleHubSelect } = await import('../services/core/contextMenuHubService.js');
    await handleHubSelect(interaction);
    return;
  }

  // /emojis roles : choix des rôles autorisés
  if (customId.startsWith('emojirole:') && interaction.isRoleSelectMenu()) {
    const { handleEmojiRolesSelect } = await import('../commands/moderation/emojis.js');
    await handleEmojiRolesSelect(interaction);
    return;
  }

  // Verdict d'un pari, réservé aux administrateurs
  if (customId.startsWith('bet:winner:') && interaction.isStringSelectMenu()) {
    const { handleBetWinnerSelect } = await import('../services/community/clanBetService.js');
    await handleBetWinnerSelect(interaction);
    return;
  }

  if (customId.startsWith('event-team-pick:') && interaction.isUserSelectMenu()) {
    const { handleTeamPick } = await import('../services/features/customEventTeams.js');
    await handleTeamPick(interaction, customId.slice('event-team-pick:'.length));
    return;
  }

  if (customId.startsWith('mkt:')) {
    if (!interaction.isStringSelectMenu()) return;
    const { handleMarketSelect } = await import('../services/economy/marketplacePanel.js');
    await handleMarketSelect(client, customId, interaction);
    return;
  }

  if (customId === 'event-result-select') {
    const eventId = interaction.values[0];
    const results = await buildEventResultsView(interaction, eventId, 0);
    await interaction.update(results);
    return;
  }

  if (customId.startsWith('cfg:')) {
    if (interaction.isChannelSelectMenu()) {
      await handleConfigChannelSelect(interaction);
    } else if (interaction.isStringSelectMenu()) {
      await handleConfigSelectMenu(interaction);
    } else {
      return;
    }
    return;
  }

  if (customId.startsWith('setup:')) {
    await handleSetupInteraction(client, guildId, interaction);
    return;
  }

  const eventRoute = parseEventQuizRoute(customId);
  if (eventRoute && interaction.isStringSelectMenu()) {
    const optionIndex = parseInt(interaction.values[0], 10);
    await handleQuizInteraction(interaction, eventRoute.questionId, optionIndex);
    return;
  }
}

export async function handleModalSubmit(interaction: ModalSubmitInteraction, client: Client): Promise<void> {
  const { customId, guildId } = interaction;

  if (customId.startsWith('help_')) {
    const { handleHelpInteraction } = await import('../commands/utility/help.js');
    await handleHelpInteraction(interaction);
    return;
  }

  if (customId.startsWith('bcfbm:')) {
    const { handleBroadcastFeedbackSubmit } = await import('../services/system/broadcastService.js');
    await handleBroadcastFeedbackSubmit(interaction);
    return;
  }

  if (customId.startsWith(GOODBYE_PREFIX)) {
    await submitGoodbyeForm(interaction);
    return;
  }

  if (!guildId) return;

  // Tournois : créer une équipe, en rejoindre une avec son code
  if (isTourneyTeamId(customId)) {
    await handleTourneyTeam(interaction);
    return;
  }

  if (customId.startsWith('mkt:')) {
    const { handleMarketModal } = await import('../services/economy/marketplacePanel.js');
    await handleMarketModal(client, customId, interaction);
    return;
  }

  // Modals des actions du hub des menus contextuels
  if (customId.startsWith('ctxhub_modal:')) {
    const { handleHubModal } = await import('../services/core/contextMenuHubService.js');
    await handleHubModal(interaction);
    return;
  }

  // Ban appeal decision modals (staff channel)
  if (customId.startsWith('appeal_modal:')) {
    const { handleAppealModalSubmit } = await import('../services/moderation/banAppealService.js');
    await handleAppealModalSubmit(client, customId, interaction);
    return;
  }

  if (customId.startsWith('tournament-team-modal:')) {
    const { handleTournamentTeamModal } = await import('../services/features/tournament/tournamentService.js');
    await handleTournamentTeamModal(interaction, customId.split(':')[1]);
    return;
  }

  if (customId.startsWith('custom-form-modal:')) {
    const parts = customId.split(':');
    const formId = parts[1];
    const eventId = parts[2];
    if (formId) {
      const { handleFormModalSubmit } = await import('../services/features/customFormService.js');
      await handleFormModalSubmit(interaction, formId, eventId || 'none');
    }
    return;
  }

  // ── Suggestion form modal ─────────────────────────────────────────────
  if (customId.startsWith('modal:qotd:')) {
    const { handleDailyQuestionModal } = await import('../services/features/dailyQuestionService.js');
    await handleDailyQuestionModal(interaction);
    return;
  }

  if (customId.startsWith('wellbeing:report:')) {
    const { handleWellbeingReportModal } = await import('../commands/utility/wellbeing.js');
    await handleWellbeingReportModal(interaction);
    return;
  }

  if (customId === 'modal:resignation:open') {
    const reason = interaction.fields.getTextInputValue('reason');
    const locale = await getEffectiveLocale(interaction);
    try {
      const teamGuildId = await resolveTeamGuildId(client, guildId!);
      const staff = await prisma.staffMember.findFirst({
        where: { guildId: teamGuildId, userId: interaction.user.id, ...(await staffOnly(teamGuildId)) },
      });

      if (!staff) {
        await interaction.reply({ content: gvwMessages.x2_ih_resign_not_staff({}, { locale }), flags: [MessageFlags.Ephemeral] });
        return;
      }

      const resignation = await prisma.staffResignation.create({
        data: {
          guildId: teamGuildId,
          staffUserId: staff.id,
          reason,
          status: 'PENDING'
        }
      });

      // MP Discord de confirmation au membre
      let dmMessageId: string | null = null;
      try {
        const serverName = interaction.guild?.name || '';
        const confirmEmbed = new EmbedBuilder()
          .setTitle(gvwMessages.x2_ih_resign_dm_title({}, { locale }))
          .setDescription(gvwMessages.x2_ih_resign_dm_desc({ reason }, { locale }))
          .setColor(COLORS.info)
          .setTimestamp()
          .setFooter({ text: gvwMessages.x2_ih_resign_dm_footer({ id: resignation.id, server: serverName ? gvwMessages.x2_ih_resign_dm_footer_server({ name: serverName }, { locale }) : '' }, { locale }) });
        const dm = await interaction.user.send({ embeds: [confirmEmbed] }).catch(() => null);
        dmMessageId = dm?.id ?? null;
      } catch {
        // Silent fail si le MP est désactivé
      }

      if (dmMessageId) {
        await prisma.staffResignation.update({
          where: { id: resignation.id },
          data: { discordMpMessageId: dmMessageId }
        }).catch(() => null);
      }

      // Notifier les managers/admins via dashboard + MP Discord
      const managers = await prisma.staffMember.findMany({
        where: {
          guildId: teamGuildId,
          grade: { in: ['Manager', 'Admin', 'Administrateur', 'Fondateur', 'Direction'] }
        }
      });

      if (managers.length > 0) {
        await notifyMany(managers.map((m: { userId: string }) => m.userId), {
          guildId: teamGuildId,
          kind: 'staff.resignation_requested',
          title: gvwMessages.x2_ih_resign_notify_title({}, { locale }),
          message: gvwMessages.x2_ih_resign_notify_message({ username: interaction.user.username, userId: interaction.user.id, reason }, { locale }),
          severity: 'WARNING',
          link: '/staff-management?tab=resignations',
          actorId: interaction.user.id,
          data: { resignationId: resignation.id },
        });
      }

      await interaction.reply({
        content: gvwMessages.x2_ih_resign_submitted({}, { locale }),
        flags: [MessageFlags.Ephemeral]
      });
    } catch (err) {
      logger.error('Handler', 'Error during resignation modal submit:', err);
      await interaction.reply({
        content: gvwMessages.x2_ih_resign_error({}, { locale }),
        flags: [MessageFlags.Ephemeral]
      });
    }
    return;
  }
  if (customId.startsWith('modal:event-ctf-submit-flag:')) {
    const eventId = customId.split(':')[2];
    if (!eventId) return;

    const flag = interaction.fields.getTextInputValue('ctf_flag_input');
    const { handleCtfFlagSubmission } = await import('../services/features/eventService.js');
    await handleCtfFlagSubmission(interaction, eventId, flag);
    return;
  }

  if (customId.startsWith('meeting_excuse_modal:')) {
    const meetingId = customId.split(':')[1];
    const reason = interaction.fields.getTextInputValue('excuse_reason');

    if (!meetingId) return;

    const locale = await getEffectiveLocale(interaction);
    const staffMember = await prisma.staffMember.findFirst({
      where: { guildId: await resolveTeamGuildId(client, guildId!), userId: interaction.user.id },
    });

    if (!staffMember) {
      await interaction.reply({ content: gvwMessages.x2_ih_excuse_member_missing({}, { locale }), flags: [MessageFlags.Ephemeral] });
      return;
    }

    try {
      await checkInMeeting(client, meetingId, staffMember.id, 'EXCUSED', reason);
      await interaction.reply({
        content: gvwMessages.x2_ih_excuse_saved({ reason }, { locale }),
        flags: [MessageFlags.Ephemeral]
      });
    } catch (error) {
      logger.error('Handler', `Error during meeting excuse modal submit: ${error}`);
      await interaction.reply({
        content: gvwMessages.x2_ih_excuse_error({}, { locale }),
        flags: [MessageFlags.Ephemeral]
      });
    }
    return;
  }

  if (customId.startsWith('cfg:')) {
    await handleConfigModal(interaction);
    return;
  }
}
