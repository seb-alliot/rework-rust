import {
  type Interaction,
  type Client,
  ModalSubmitInteraction,
  MessageFlags,
  type AnySelectMenuInteraction,
  PermissionFlagsBits,
  type GuildMember,
} from 'discord.js';
import prisma from '../utils/db.js';
import { getCachedGuild } from '../utils/cache.js';
import { logger } from '../utils/logger.js';
import { handleRecruitmentButton } from '../services/staff/recruitmentService.js';
import { getEffectiveLocale, getLocale, resolveGuildLocale } from '../utils/i18n.js';
import * as gvwMessages from '../lib/paraglide/messages.js';
import type { ActionInteraction } from '../utils/actionMenu.js';
import { TOURNEY_PREFIX, handleTourneyInteraction } from '../services/features/tournaments/tournamentsService.js';
import { handleTourneyReport, isTourneyReportId } from '../services/features/tournaments/tournamentReport.js';
import { handleTourneyTeam, isTourneyTeamId } from '../services/features/tournaments/tournamentTeams.js';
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

  // ── Paris, tournois, appels ──
  if (await routeSharedAction(interaction)) return;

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

  // Recruitment ticket buttons
  if (customId.startsWith('recruit:')) {
    await handleRecruitmentButton(client, customId, interaction);
    return;
  }

  // Staff server lifecycle buttons (offboarding kick/keep)
  // L'Archipel (/archipelago) - navigation, îles, classement
  if (customId.startsWith('arc:')) {
    const { handleArchipelagoButton } = await import('../services/features/archipelago/archipelagoPanel.js');
    await handleArchipelagoButton(interaction);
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
}

export async function handleSelectMenu(interaction: AnySelectMenuInteraction, client: Client): Promise<void> {
  const { customId, guildId } = interaction;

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

}

export async function handleModalSubmit(interaction: ModalSubmitInteraction, client: Client): Promise<void> {
  const { customId, guildId } = interaction;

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
}
