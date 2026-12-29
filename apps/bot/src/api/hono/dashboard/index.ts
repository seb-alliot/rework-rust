/**
 * Routes `/api/dashboard/*` servies par Hono.
 *
 * Ce qui n'est pas encore ici passe par `routes/dashboard.ts` (ancien routeur),
 * atteint quand aucune route Hono ne correspond.
 */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { createMembersRouter } from '../../routes/dashboard/members.js';
import { createGeneralistModulesRouter } from '../../routes/dashboard/generalistModules.js';
import { createEconomyRouter } from '../../routes/dashboard/economy.js';
import { createClansRouter } from '../../routes/dashboard/clans.js';
import { createAnalyticsRouter } from '../../routes/dashboard/analytics.js';
import { createGeneralRouter, createGuildGeneralRouter } from '../../routes/dashboard/general.js';
import { createCustomBotRouter } from '../../routes/dashboard/customBot.js';
import { createHomeWidgetsRouter } from '../../routes/dashboard/homeWidgets.js';
import { createAegisRouter } from '../../routes/dashboard/aegis.js';
import { createVisionRouter } from '../../routes/dashboard/visionRoutes.js';
import { createRaidProtectionRouter } from '../../routes/dashboard/raidProtection.js';
import { createChannelsManagementRouter } from '../../routes/dashboard/modules/channels-management.js';
import { createTicketHelpdeskRouter } from '../../routes/dashboard/modules/ticketHelpdesk.js';
import { createTicketsRouter } from '../../routes/dashboard/modules/tickets.js';
import { createTranscriptsRouter } from '../../routes/dashboard/transcripts.js';
import { createTagAutomodRouter } from '../../routes/dashboard/modules/tag-automod.js';
import { createSocialFollowsRouter } from '../../routes/dashboard/modules/social-follows.js';
import { createArchipelagoRouter } from '../../routes/dashboard/archipelago.js';
import { createBirthdaysRouter } from '../../routes/dashboard/birthdays.js';
import { createMarketplaceRouter } from '../../routes/dashboard/marketplace.js';
import { createDailyQuestionsRouter } from '../../routes/dashboard/dailyQuestions.js';
import { createConfessionsRouter } from '../../routes/dashboard/confessions.js';
import { createWorkflowsRouter } from '../../routes/dashboard/workflows.js';
import { createBackupsRouter } from '../../routes/dashboard/backups.js';
import { createMemberProfileRouter } from '../../routes/dashboard/memberProfile.js';
import { createAutomodSimulationRouter } from '../../routes/dashboard/automodSimulation.js';
import { createLogsApiRouter } from '../../routes/dashboard/modules/logsApi.js';
import { createModuleToggleRouter } from '../../routes/dashboard/modules/modules.js';
import { createMcpKeysRouter } from '../../routes/dashboard/mcp.js';
import { createAiSettingsRouter } from '../../routes/dashboard/aiSettings.js';
import { createAiAssistRouter } from '../../routes/dashboard/aiAssist.js';
import { createSatisfactionRouter } from '../../routes/dashboard/satisfaction.js';

export function createDashboardRouter(client: Client) {
  const router = new Hono();

  router.route('/', createSatisfactionRouter(client));

  router.route('/', createMcpKeysRouter(client));
  router.route('/', createAiSettingsRouter(client));
  router.route('/', createAiAssistRouter(client));
  router.route('/', createModuleToggleRouter(client));
  router.route('/', createLogsApiRouter(client));
  router.route('/', createAutomodSimulationRouter(client));
  router.route('/', createMemberProfileRouter(client));
  router.route('/', createBackupsRouter(client));
  router.route('/', createWorkflowsRouter(client));
  router.route('/', createBirthdaysRouter(client));
  router.route('/', createConfessionsRouter(client));
  router.route('/', createArchipelagoRouter(client));
  router.route('/', createMarketplaceRouter(client));
  router.route('/', createDailyQuestionsRouter(client));
  router.route('/', createSocialFollowsRouter(client));
  router.route('/', createTagAutomodRouter(client));
  router.route('/', createTicketHelpdeskRouter(client));
  router.route('/', createTicketsRouter(client));
  router.route('/', createTranscriptsRouter(client));
  router.route('/', createChannelsManagementRouter(client));
  router.route('/', createRaidProtectionRouter(client));
  router.route('/', createVisionRouter(client));
  router.route('/', createAegisRouter(client));
  router.route('/', createHomeWidgetsRouter(client));
  router.route('/', createCustomBotRouter(client));
  router.route('/', createGeneralRouter(client));
  router.route('/', createGuildGeneralRouter(client));
  router.route('/', createMembersRouter(client));
  router.route('/', createGeneralistModulesRouter(client));
  router.route('/', createEconomyRouter(client));
  router.route('/', createClansRouter(client));
  router.route('/', createAnalyticsRouter(client));
  return router;
}
