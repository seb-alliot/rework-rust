# Routes of the bot

Written by a script that reads `apps/bot/src/api`; the MCP tools and the branches of
`routes/admin.ts`, which reads its path by hand, are not listed. What a route needs is
found by following the functions it calls, four calls deep: a first idea to check when
a route is ported.

- **database** (402): only the database.
- **reads Discord** (367): also names, roles or channels the bot holds in memory.
- **acts on Discord** (243): sends, changes or deletes something there.
- **in Rust** (41): already answered by `src/url.rs`.

## `hono/routes/adminSites.ts`

7 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/admin/sites` | reads Discord |
| GET | `/api/admin/sites/reports` | database |
| PATCH | `/api/admin/sites/reports/:reportId` | database |
| POST | `/api/admin/sites/:siteId/suspend` | database |
| POST | `/api/admin/sites/:siteId/unsuspend` | database |
| GET | `/api/admin/sites/templates` | database |
| POST | `/api/admin/sites/templates/:templateId/hidden` | database |

## `hono/routes/auth.ts`

7 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/auth/discord/login` | in Rust |
| GET | `/api/auth/discord/widget-login` | in Rust |
| GET | `/api/auth/discord/callback` | in Rust |
| GET | `/api/auth/session` | in Rust |
| POST | `/api/auth/migrate` | database |
| POST | `/api/auth/logout` | in Rust |
| POST | `/api/auth/discord/token-exchange` | database |

## `hono/routes/billing.ts`

7 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/billing/webhook` | acts on Discord |
| GET | `${GUARDED}/network` | reads Discord |
| POST | `${GUARDED}/network` | database |
| POST | `${GUARDED}/network/guilds` | reads Discord |
| DELETE | `${GUARDED}/network/guilds/:targetGuildId` | database |
| GET | `/api/dashboard/billing/overview` | acts on Discord |
| POST | `/api/dashboard/billing/owned/:guildId/portal` | acts on Discord |

## `hono/routes/config.ts`

1 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/internal/custom-domains/traefik` | database |

## `hono/routes/public/embedWidgets.ts`

1 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/widgets/:guildId/embed` | reads Discord |

## `hono/routes/public/funnel.ts`

1 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/public/funnel` | database |

## `hono/routes/public/invite.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/robots.txt` | database |
| GET | `/api/public/invite` | in Rust |

## `hono/routes/public/og.ts`

3 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/og/preview` | reads Discord |
| GET | `/api/og/image` | reads Discord |
| GET | `/api/og/oembed` | reads Discord |

## `hono/routes/public/ogWrapped.ts`

9 routes, 0 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/og/wrapped/launch.png` | database |
| GET | `/api/og/wrapped/:file` | database |
| GET | `/api/og/wrapped/server/:file` | database |
| GET | `/api/og/wrapped/:token/card/:file` | database |
| GET | `/api/og/wrapped/:token/slide/:file` | database |
| GET | `/api/og/wrapped/server/:guildId/card/:file` | database |
| GET | `/api/og/wrapped/server/:guildId/slide/:file` | database |
| GET | `/w/:token` | database |
| GET | `/w/s/:guildId` | database |

## `hono/routes/public/planningCalendar.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/planning/:file` | reads Discord |

## `hono/routes/public/publicCommunity.ts`

12 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/guilds/:guildId/theme` | reads Discord |
| GET | `/api/public/guilds/:guildId/leveling` | reads Discord |
| GET | `/api/public/guilds/:guildId/ranked` | reads Discord |
| GET | `/api/public/guilds/:guildId/giveaways` | reads Discord |
| GET | `/api/public/guilds/:guildId/giveaways/:giveawayId` | reads Discord |
| GET | `/api/public/guilds/:guildId/lotteries` | database |
| GET | `/api/public/guilds/:guildId/lotteries/:lotteryId` | database |
| GET | `/api/public/guilds/:guildId/brackets/:tournamentId` | reads Discord |
| GET | `/api/public/guilds/:guildId/tournaments/:eventId` | reads Discord |
| GET | `/api/public/guilds/:guildId/quizzes/:eventId` | database |
| POST | `/api/public/guilds/:guildId/quizzes/:eventId/answer` | reads Discord |
| GET | `/api/public/transcripts/:transcriptId/access` | reads Discord |

## `hono/routes/public/publicFiles.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/transcripts/:transcriptId` | database |
| GET | `/api/public/sanction-evidence/:fileId` | database |

## `hono/routes/public/publicForms.ts`

7 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/forms/:formId` | database |
| POST | `/api/public/forms/:formId/submit` | acts on Discord |
| GET | `/api/public/custom-forms/:formId` | database |
| POST | `/api/public/custom-forms/:formId/submit` | acts on Discord |
| GET | `/api/public/appeal/:guildId` | reads Discord |
| POST | `/api/public/appeal/:guildId/submit` | database |
| POST | `/api/public/appeal/:guildId/info-response` | database |

## `hono/routes/public/publicMisc.ts`

10 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/broadcast-media/:token` | database |
| GET | `/.well-known/oauth-authorization-server` | database |
| GET | `/.well-known/openid-configuration` | database |
| GET | `/.well-known/oauth-protected-resource` | database |
| GET | `/.well-known/oauth-protected-resource/api/mcp/:guildId` | database |
| GET | `/.well-known/oauth-authorization-server/api/mcp/:guildId` | database |
| GET | `/.well-known/openid-configuration/api/mcp/:guildId` | database |
| GET | `/api/public/profile/:userId/activity-image` | database |
| GET | `/api/public/rss/:guildId/:category?/:subcategory?` | reads Discord |
| GET | `/api/public/guilds/:guildId/news` | database |

## `hono/routes/public/publicRpgClans.ts`

3 routes, 18 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/guilds/:guildId/rpg` | reads Discord |
| GET | `/api/public/guilds/:guildId/clans/search` | reads Discord |
| GET | `/api/public/guilds/:guildId/clans` | reads Discord |

## `hono/routes/public/publicShop.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/shop/:guildId` | reads Discord |

## `hono/routes/public/publicTickets.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/tickets/:guildId/info` | reads Discord |
| POST | `/api/public/tickets/:guildId` | database |
| GET | `/api/public/tickets/track/:token` | reads Discord |
| POST | `/api/public/tickets/track/:token/reply` | database |
| POST | `/api/public/tickets/:guildId/inbound-email` | database |

## `hono/routes/public/siteApi.ts`

12 routes, 35 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site/redirect` | database |
| GET | `/api/site/:siteId/forum/fragment/:kind/:id` | reads Discord |
| POST | `/api/site/:siteId/forum/categories/:categoryId/topics` | acts on Discord |
| POST | `/api/site/:siteId/forum/topics/:topicId/posts` | acts on Discord |
| POST | `/api/site/:siteId/forum/topics/:topicId/accept` | acts on Discord |
| DELETE | `/api/site/:siteId/forum/posts/:postId` | reads Discord |
| GET | `/api/site/:siteId/pages/:pageId/comments` | reads Discord |
| POST | `/api/site/:siteId/pages/:pageId/comments` | acts on Discord |
| POST | `/api/site/:siteId/report` | database |
| POST | `/api/site/:siteId/tickets` | acts on Discord |
| POST | `/api/site/:siteId/tickets/:ticketId/messages` | acts on Discord |
| POST | `/api/site/:siteId/applications/:candidatureId/messages` | acts on Discord |

## `hono/routes/public/siteRender.ts`

2 routes, 17 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site/robots.txt` | database |
| GET | `/api/site/render/s/*` | acts on Discord |

## `hono/routes/public/stats.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/stats/icons/:guildId` | acts on Discord |

## `hono/routes/shopAdmin.ts`

10 routes, 17 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/shop-admin/:guildId` | reads Discord |
| PUT | `/api/shop-admin/:guildId/settings` | database |
| POST | `/api/shop-admin/:guildId/offers` | reads Discord |
| POST | `/api/shop-admin/:guildId/offers/reorder` | database |
| PATCH | `/api/shop-admin/:guildId/offers/:offerId` | reads Discord |
| DELETE | `/api/shop-admin/:guildId/offers/:offerId` | database |
| POST | `/api/shop-admin/:guildId/codes` | database |
| PATCH | `/api/shop-admin/:guildId/codes/:codeId` | database |
| DELETE | `/api/shop-admin/:guildId/codes/:codeId` | database |
| POST | `/api/shop-admin/:guildId/orders/:orderId/decide` | acts on Discord |

## `hono/routes/siteAdmin.ts`

46 routes, 29 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site-editor/mine` | acts on Discord |
| GET | `/api/site-admin/:guildId/pages/:pageId` | database |
| PATCH | `/api/site-admin/:guildId/pages/:pageId` | database |
| DELETE | `/api/site-admin/:guildId/pages/:pageId` | database |
| POST | `/api/site-admin/:guildId/pages/:pageId/publish` | acts on Discord |
| POST | `/api/site-admin/:guildId/pages/:pageId/unpublish` | database |
| POST | `/api/site-admin/:guildId/pages/:pageId/schedule` | database |
| POST | `/api/site-admin/:guildId/pages/:pageId/preview` | database |
| GET | `/api/site-admin/:guildId/pages/:pageId/revisions` | database |
| GET | `/api/site-admin/:guildId/pages/:pageId/revisions/:revisionId` | database |
| POST | `/api/site-admin/:guildId/pages/:pageId/revisions/:revisionId/restore` | database |
| GET | `/api/site-admin/:guildId/assets` | database |
| POST | `/api/site-admin/:guildId/assets` | database |
| POST | `/api/site-admin/:guildId/visuals` | reads Discord |
| GET | `/api/site-admin/:guildId/stock` | acts on Discord |
| POST | `/api/site-admin/:guildId/stock/import` | acts on Discord |
| GET | `/api/site-admin/:guildId/templates` | reads Discord |
| POST | `/api/site-admin/:guildId/templates` | reads Discord |
| POST | `/api/site-admin/:guildId/templates/undo` | database |
| POST | `/api/site-admin/:guildId/templates/keep` | database |
| POST | `/api/site-admin/:guildId/templates/:templateId/apply` | reads Discord |
| POST | `/api/site-admin/:guildId/templates/:templateId/report` | database |
| DELETE | `/api/site-admin/:guildId/templates/:templateId` | database |
| DELETE | `/api/site-admin/:guildId/assets/:assetId` | database |
| GET | `/api/site-admin/:guildId/comments` | database |
| PATCH | `/api/site-admin/:guildId/comments/:commentId` | reads Discord |
| DELETE | `/api/site-admin/:guildId/comments/:commentId` | database |
| GET | `/api/site-admin/:guildId/analytics` | database |
| GET | `/api/site-admin/:guildId/votes` | reads Discord |
| POST | `/api/site-admin/:guildId/votes` | database |
| POST | `/api/site-admin/:guildId/votes/reorder` | database |
| PATCH | `/api/site-admin/:guildId/votes/:voteSiteId` | database |
| POST | `/api/site-admin/:guildId/votes/:voteSiteId/secret` | database |
| DELETE | `/api/site-admin/:guildId/votes/:voteSiteId` | database |
| POST | `/api/site-admin/:guildId/auto/weekly` | acts on Discord |
| POST | `/api/site-admin/:guildId/auto/module-pages` | acts on Discord |
| GET | `/api/site-admin/:guildId/forum` | reads Discord |
| POST | `/api/site-admin/:guildId/forum/categories` | acts on Discord |
| POST | `/api/site-admin/:guildId/forum/categories/reorder` | database |
| PATCH | `/api/site-admin/:guildId/forum/categories/:categoryId` | acts on Discord |
| DELETE | `/api/site-admin/:guildId/forum/categories/:categoryId` | reads Discord |
| POST | `/api/site-admin/:guildId/forum/categories/:categoryId/import` | reads Discord |
| POST | `/api/site-admin/:guildId/forum/topics/:topicId/flags` | reads Discord |
| DELETE | `/api/site-admin/:guildId/forum/posts/:postId` | reads Discord |
| GET | `/api/site-admin/:guildId/staff-profile` | database |
| PUT | `/api/site-admin/:guildId/staff-profile` | database |

## `hono/routes/verification.ts`

5 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/verify/callback` | acts on Discord |
| GET | `/api/verify/:guildId/:token` | reads Discord |
| POST | `/api/verify/:guildId/:token/captcha` | acts on Discord |
| GET | `/api/verify/:guildId/:token/oauth` | database |
| POST | `/api/verify/:guildId/:token/complete` | acts on Discord |

## `routes/admin.ts`

2 routes, 0 tables.

| | Route | Needs |
|---|---|---|
| ALL | `/api/admin` | database |
| ALL | `/api/admin/*` | database |

## `routes/dashboard/adminLock.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/admin-lock` | database |
| GET | `…/admin-lock/:requestId` | database |
| POST | `…/admin-lock/:requestId/decide` | acts on Discord |

## `routes/dashboard/aegis.ts`

5 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/aegis` | database |
| PATCH | `…/aegis` | database |
| POST | `…/aegis/test` | database |
| GET | `…/aegis/detections` | reads Discord |
| POST | `…/aegis/detections/:detectionId/:verdict{confirm/dismiss/unslow}` | acts on Discord |

## `routes/dashboard/analytics.ts`

33 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/analytics/ask` | database |
| POST | `…/analytics/rescan-members` | reads Discord |
| ALL | `…/analytics/annotations` | database |
| DELETE | `…/analytics/annotations/:id` | reads Discord |
| ALL | `…/analytics/views` | database |
| DELETE | `…/analytics/views/:id` | database |
| ALL | `…/analytics/:kind{alerts/reports}` | database |
| ALL | `…/analytics/:kind{alerts/reports}/:id` | database |
| ALL | `…/analytics/:kind{alerts/reports}/:id/:tail` | database |
| GET | `…/analytics/activity/:view{hourly/rankings/breakdown}` | database |
| GET | `…/analytics/audience/:view{engagement/cohorts/funnel/lifecycle}` | database |
| GET | `…/analytics/conversation/:view{responses/concentration/channel-health/network}` | database |
| GET | `…/analytics/commands/stats` | database |
| GET | `…/analytics/reaction-roles/stats` | database |
| GET | `…/analytics/climate` | database |
| GET | `…/analytics/server-tags` | database |
| GET | `…/analytics/boosts` | database |
| GET | `…/analytics/servers/:targetGuildId/insights` | database |
| GET | `…/analytics/servers/:targetGuildId` | database |
| GET | `…/analytics/members/overview` | database |
| GET | `…/analytics/insights/:view{growth/moderation/staff/words}` | database |
| GET | `…/analytics/:section{content/activity/channel-tree/filters}` | database |
| GET | `…/analytics/:section{categories}/:categoryId` | database |
| GET | `…/analytics/advanced` | database |
| GET | `…/analytics/channels/:channelId` | database |
| GET | `…/analytics/members` | database |
| GET | `…/analytics/correlation` | database |
| GET | `…/analytics/invites` | reads Discord |
| GET | `…/analytics/heatmap` | database |
| GET | `…/analytics/weekly-comparison` | database |
| GET | `…/analytics/growth-retention` | database |
| GET | `…/analytics/interactions` | reads Discord |
| GET | `…/analytics` | reads Discord |

## `routes/dashboard/auditEvents.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/audit-events` | reads Discord |
| GET | `…/audit-events/config` | reads Discord |
| PATCH | `…/audit-events/config` | reads Discord |
| GET | `…/audit-events/executors` | reads Discord |

## `routes/dashboard/automodSimulation.ts`

1 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/automod/simulate` | reads Discord |

## `routes/dashboard/backups.ts`

6 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/backups` | database |
| POST | `…/backups` | reads Discord |
| DELETE | `…/backups/:backupId` | database |
| POST | `…/backups/:backupId/restore` | acts on Discord |
| GET | `…/backups/:backupId/export` | database |
| POST | `…/backups/import` | database |

## `routes/dashboard/banAppeals.ts`

10 routes, 21 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/appeals` | database |
| GET | `…/appeals/config` | database |
| PUT | `…/appeals/config` | database |
| GET | `…/appeals/blacklist` | database |
| DELETE | `…/appeals/blacklist/:userId` | database |
| GET | `…/appeals/moderator-stats` | database |
| POST | `…/appeals/:appealId/items/:itemId` | acts on Discord |
| GET | `…/appeals/:appealId` | database |
| POST | `…/appeals/:appealId/decide` | acts on Discord |
| POST | `…/appeals/:appealId/request-info` | acts on Discord |

## `routes/dashboard/birthdays.ts`

6 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/birthdays` | reads Discord |
| PATCH | `…/birthdays/config` | reads Discord |
| POST | `…/birthdays/test` | acts on Discord |
| GET | `…/birthdays/calendar.png` | reads Discord |
| POST | `…/birthdays/panel` | acts on Discord |
| POST | `…/birthdays/role` | acts on Discord |

## `routes/dashboard/campaigns.ts`

7 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/campaigns` | database |
| POST | `…/campaigns/audience-preview` | reads Discord |
| POST | `…/campaigns` | reads Discord |
| PATCH | `…/campaigns/:campaignId` | reads Discord |
| DELETE | `…/campaigns/:campaignId` | reads Discord |
| POST | `…/campaigns/:campaignId/status` | reads Discord |
| GET | `…/campaigns/:campaignId/report` | database |

## `routes/dashboard/channelHealth.ts`

6 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channel-health` | database |
| GET | `…/channel-health/analyse` | reads Discord |
| PUT | `…/channel-health/config` | database |
| POST | `…/channel-health/alerts/:alertId/resolve` | database |
| POST | `…/channel-health/split` | acts on Discord |
| POST | `…/channel-health/archive` | acts on Discord |

## `routes/dashboard/channelLinks.ts`

11 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channel-links` | reads Discord |
| GET | `…/channel-links/other-guilds` | acts on Discord |
| POST | `…/channel-links/direct` | acts on Discord |
| GET | `…/channel-links/invites` | database |
| POST | `…/channel-links/invites` | reads Discord |
| PATCH | `…/channel-links/:groupId` | reads Discord |
| DELETE | `…/channel-links/:groupId` | acts on Discord |
| POST | `…/channel-links/:groupId/members` | acts on Discord |
| PATCH | `…/channel-links/:groupId/members/:memberId` | reads Discord |
| DELETE | `…/channel-links/:groupId/members/:memberId` | acts on Discord |
| POST | `…/channel-links/:groupId/invite` | acts on Discord |

## `routes/dashboard/clans.ts`

13 routes, 19 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/clans` | reads Discord |
| PATCH | `…/clans` | reads Discord |
| POST | `…/clans` | reads Discord |
| PUT | `…/clans/:subAction` | reads Discord |
| DELETE | `…/clans/:subAction` | reads Discord |
| POST | `…/clans/distribute` | acts on Discord |
| POST | `…/clans/clear` | acts on Discord |
| POST | `…/clans/reset-season` | acts on Discord |
| POST | `…/clans/reset-all` | acts on Discord |
| POST | `…/clans/rollback-season` | acts on Discord |
| GET | `…/clans/bets` | reads Discord |
| DELETE | `…/clans/bets/debts/:userId` | reads Discord |
| POST | `…/clans/points` | reads Discord |

## `routes/dashboard/customBot.ts`

8 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/custom-bot` | acts on Discord |
| PATCH | `…/custom-bot` | acts on Discord |
| POST | `…/custom-bot/domain/verify` | acts on Discord |
| POST | `…/custom-bot/validate` | acts on Discord |
| POST | `…/custom-bot/start` | acts on Discord |
| POST | `…/custom-bot/stop` | acts on Discord |
| POST | `…/custom-bot/switch` | acts on Discord |
| POST | `…/custom-bot/revert` | acts on Discord |

## `routes/dashboard/customForms.ts`

7 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/custom-forms` | database |
| POST | `…/custom-forms` | database |
| POST | `…/custom-forms/:formId/duplicate` | database |
| GET | `…/custom-forms/:formId` | database |
| PATCH | `…/custom-forms/:formId` | acts on Discord |
| DELETE | `…/custom-forms/:formId` | acts on Discord |
| GET | `…/custom-forms/:formId/submissions` | reads Discord |

## `routes/dashboard/discordAutomod.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/automod/discord-events` | reads Discord |

## `routes/dashboard/doingLists.ts`

19 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| DELETE | `…/doing-lists/:listId/items/:itemId/links/:linkId` | database |
| GET | `…/doing-lists` | database |
| POST | `…/doing-lists` | database |
| GET | `…/doing-lists/assignees` | database |
| GET | `…/doing-lists/search` | database |
| GET | `…/doing-lists/for/:source` | database |
| GET | `…/doing-lists/:listId` | database |
| PATCH | `…/doing-lists/:listId` | database |
| DELETE | `…/doing-lists/:listId` | database |
| PUT | `…/doing-lists/:listId/columns/order` | database |
| POST | `…/doing-lists/:listId/columns` | database |
| PATCH | `…/doing-lists/:listId/columns/:columnId` | database |
| DELETE | `…/doing-lists/:listId/columns/:columnId` | database |
| POST | `…/doing-lists/:listId/items` | database |
| GET | `…/doing-lists/:listId/items/:itemId/events` | database |
| POST | `…/doing-lists/:listId/items/:itemId/comments` | database |
| POST | `…/doing-lists/:listId/items/:itemId/links` | database |
| PATCH | `…/doing-lists/:listId/items/:itemId` | acts on Discord |
| DELETE | `…/doing-lists/:listId/items/:itemId` | database |

## `routes/dashboard/drops.ts`

5 routes, 12 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/drops` | database |
| GET | `…/drops/history` | database |
| GET | `…/drops/history/:dropId` | reads Discord |
| PUT | `…/drops` | reads Discord |
| PUT | `…/drops/:subAction` | reads Discord |

## `routes/dashboard/economy.ts`

62 routes, 35 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/economy/rpg-channels` | database |
| PUT | `…/economy/rpg-channels` | reads Discord |
| GET | `…/economy/gambling` | database |
| PUT | `…/economy/gambling` | reads Discord |
| GET | `…/economy/config` | database |
| PATCH | `…/economy/config` | reads Discord |
| GET | `…/economy/items` | database |
| POST | `…/economy/items` | reads Discord |
| POST | `…/economy/items/difficulty` | reads Discord |
| DELETE | `…/economy/items/:itemId` | reads Discord |
| GET | `…/economy/monsters` | reads Discord |
| POST | `…/economy/monsters` | reads Discord |
| POST | `…/economy/monsters/difficulty` | reads Discord |
| GET | `…/economy/monsters/export` | database |
| POST | `…/economy/monsters/import` | reads Discord |
| PATCH | `…/economy/monsters/:monsterId` | reads Discord |
| DELETE | `…/economy/monsters/:monsterId` | reads Discord |
| GET | `…/economy/quests` | database |
| POST | `…/economy/quests` | reads Discord |
| DELETE | `…/economy/quests/:questId` | reads Discord |
| GET | `…/economy/fish` | database |
| POST | `…/economy/fish` | reads Discord |
| GET | `…/economy/dungeons` | reads Discord |
| POST | `…/economy/dungeons` | reads Discord |
| DELETE | `…/economy/dungeons/:id/first-clear` | reads Discord |
| GET | `…/economy/tower` | reads Discord |
| POST | `…/economy/tower` | reads Discord |
| POST | `…/economy/tower/layout` | reads Discord |
| GET | `…/economy/tower/clan` | reads Discord |
| POST | `…/economy/tower/clan` | reads Discord |
| POST | `…/economy/tower/clan/layout` | reads Discord |
| POST | `…/economy/tower/preview` | database |
| POST | `…/economy/tower/simulate` | database |
| POST | `…/economy/tower/reset` | reads Discord |
| POST | `…/economy/tower/season` | reads Discord |
| POST | `…/economy/tower/rewards` | reads Discord |
| DELETE | `…/economy/tower/rewards/:id` | reads Discord |
| GET | `…/economy/titles` | reads Discord |
| POST | `…/economy/titles` | reads Discord |
| DELETE | `…/economy/titles/:titleId` | reads Discord |
| GET | `…/economy/recipes` | database |
| POST | `…/economy/recipes` | reads Discord |
| DELETE | `…/economy/recipes/:recipeId` | reads Discord |
| GET | `…/economy/raid` | reads Discord |
| POST | `…/economy/raid/bosses` | reads Discord |
| POST | `…/economy/raid/seed` | reads Discord |
| POST | `…/economy/raid/start` | acts on Discord |
| DELETE | `…/economy/raid/bosses/:bossId` | reads Discord |
| GET | `…/economy/players` | reads Discord |
| GET | `…/economy/players/:userId/inventory` | database |
| POST | `…/economy/players/:userId/inventory` | reads Discord |
| DELETE | `…/economy/players/:userId/inventory/:itemId` | reads Discord |
| PATCH | `…/economy/players/:userId` | reads Discord |
| GET | `…/economy/events` | database |
| POST | `…/economy/events` | reads Discord |
| PATCH | `…/economy/events/:eventId` | reads Discord |
| DELETE | `…/economy/events/:eventId` | reads Discord |
| GET | `…/economy/guilds` | reads Discord |
| PATCH | `…/economy/guilds/:rpgGuildId` | reads Discord |
| DELETE | `…/economy/guilds/:rpgGuildId/members/:userId` | reads Discord |
| DELETE | `…/economy/guilds/:rpgGuildId` | reads Discord |
| POST | `…/economy/reset` | reads Discord |

## `routes/dashboard/evaluations.ts`

3 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/evaluations` | reads Discord |
| POST | `…/evaluations/generate` | reads Discord |
| PATCH | `…/evaluations/:evaluationId` | reads Discord |

## `routes/dashboard/events.ts`

18 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/events/:eventId/tournament` | reads Discord |
| POST | `…/events/:eventId/tournament/generate` | database |
| POST | `…/events/:eventId/tournament/reset` | database |
| POST | `…/events/:eventId/tournament/swap` | database |
| PUT | `…/events/:eventId/tournament/matches/:stage/:round/:position` | database |
| DELETE | `…/events/:eventId/tournament/matches/:stage/:round/:position` | database |
| GET | `…/events` | database |
| POST | `…/events` | acts on Discord |
| GET | `…/events/:eventId` | database |
| DELETE | `…/events/:eventId` | acts on Discord |
| POST | `…/events/:eventId/publish` | acts on Discord |
| POST | `…/events/:eventId/next` | acts on Discord |
| POST | `…/events/:eventId/prev` | acts on Discord |
| POST | `…/events/:eventId/finish` | acts on Discord |
| PATCH | `…/events/:eventId` | acts on Discord |
| GET | `…/events/:eventId/stats` | database |
| GET | `…/events/:eventId/registrations` | reads Discord |
| DELETE | `…/events/:eventId/registrations/:userId` | database |

## `routes/dashboard/general.ts`

17 routes, 29 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/dashboard/translate` | acts on Discord |
| GET | `/api/dashboard/guilds` | reads Discord |
| GET | `/api/dashboard/presets/shared/:shareToken` | acts on Discord |
| POST | `…/onboarding/complete` | in Rust |
| GET | `…/onboarding/state` | in Rust |
| PUT | `…/onboarding/state` | in Rust |
| GET | `…/channels` | in Rust |
| POST | `…/activate` | database |
| GET | `…/user-settings` | in Rust |
| PUT | `…/user-settings` | in Rust |
| GET | `…/layout-presets` | database |
| POST | `…/layout-presets` | database |
| POST | `…/layout-presets/import` | database |
| DELETE | `…/layout-presets/:presetId` | database |
| POST | `…/layout-presets/:presetId/share` | database |
| POST | `…/layout-presets/:presetId/apply` | database |
| GET | `…/exports/progression` | reads Discord |

## `routes/dashboard/generalistModules.ts`

55 routes, 30 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/leveling/role-resync` | database |
| POST | `…/leveling/role-resync` | acts on Discord |
| GET | `…/leveling` | reads Discord |
| GET | `…/leveling/leaderboard` | reads Discord |
| GET | `…/leveling/curve-impact` | database |
| POST | `…/leveling/level-up-channel` | acts on Discord |
| PATCH | `…/leveling` | reads Discord |
| POST | `…/leveling/rewards` | database |
| DELETE | `…/leveling/rewards/:rewardId` | database |
| POST | `…/leveling/import/extract` | database |
| POST | `…/leveling/import` | acts on Discord |
| GET | `…/giveaways/config` | database |
| PUT | `…/giveaways/config` | acts on Discord |
| GET | `…/giveaways/config/presets` | database |
| POST | `…/giveaways/config/presets` | reads Discord |
| PUT | `…/giveaways/config/presets/:presetId` | database |
| DELETE | `…/giveaways/config/presets/:presetId` | database |
| GET | `…/giveaways/items` | database |
| GET | `…/giveaways/templates` | database |
| POST | `…/giveaways/templates` | reads Discord |
| PUT | `…/giveaways/templates/:templateId` | reads Discord |
| DELETE | `…/giveaways/templates/:templateId` | database |
| GET | `…/giveaways` | reads Discord |
| POST | `…/giveaways` | acts on Discord |
| POST | `…/giveaways/:giveawayId/end` | acts on Discord |
| POST | `…/giveaways/:giveawayId/reroll` | acts on Discord |
| DELETE | `…/giveaways/:giveawayId` | reads Discord |
| POST | `…/announcement/autorole-rescan` | reads Discord |
| GET | `…/announcement` | database |
| PATCH | `…/announcement` | reads Discord |
| GET | `…/welcome-thread` | database |
| PATCH | `…/welcome-thread` | reads Discord |
| PUT | `…/welcome-thread/steps` | reads Discord |
| PUT | `…/welcome-thread/pages` | reads Discord |
| GET | `…/reaction-roles` | reads Discord |
| POST | `…/reaction-roles` | acts on Discord |
| GET | `…/reaction-roles/presets/:key` | reads Discord |
| POST | `…/reaction-roles/:menuId/republish` | acts on Discord |
| PATCH | `…/reaction-roles/:menuId` | acts on Discord |
| DELETE | `…/reaction-roles/:menuId` | acts on Discord |
| GET | `…/triggers` | database |
| POST | `…/triggers` | reads Discord |
| PATCH | `…/triggers/:id` | reads Discord |
| DELETE | `…/triggers/:id` | reads Discord |
| GET | `…/triggers/emojis` | reads Discord |
| GET | `…/automod` | reads Discord |
| PATCH | `…/automod` | acts on Discord |
| POST | `…/embed-builder` | acts on Discord |
| GET | `…/fun` | database |
| PATCH | `…/fun` | reads Discord |
| GET | `…/fun/confessions` | database |
| POST | `…/fun/counting/reset` | reads Discord |
| POST | `…/fun/guess-number/reset` | reads Discord |
| POST | `…/fun/word-chain/reset` | reads Discord |
| POST | `…/fun/emoji-riddle/reset` | reads Discord |

## `routes/dashboard/ghostMembers.ts`

7 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/ghost-members` | database |
| GET | `…/ghost-members/members` | reads Discord |
| PATCH | `…/ghost-members/config` | database |
| POST | `…/ghost-members/recompute` | database |
| POST | `…/ghost-members/prune/preview` | reads Discord |
| POST | `…/ghost-members/prune` | acts on Discord |
| GET | `…/ghost-members/runs` | database |

## `routes/dashboard/homeTasks.ts`

1 routes, 24 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/home-tasks` | reads Discord |

## `routes/dashboard/homeWidgets.ts`

1 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/home-widgets` | reads Discord |

## `routes/dashboard/leadership.ts`

3 routes, 15 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/dashboard/users/:userId/profile` | reads Discord |
| GET | `/api/dashboard/users/:userId/staff-stats` | reads Discord |
| GET | `…/leadership` | reads Discord |

## `routes/dashboard/leadership/absences.ts`

13 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/absences` | database |
| GET | `…/absences/calendar-data` | database |
| GET | `…/absences/planning-extras` | reads Discord |
| GET | `…/absences/ical-link` | database |
| POST | `…/absences/ical-link/regenerate` | database |
| GET | `…/absences/superiors` | reads Discord |
| GET | `…/absences/config` | database |
| POST | `…/absences/config` | database |
| PUT | `…/absences/approval` | reads Discord |
| POST | `…/absences` | acts on Discord |
| PATCH | `…/absences/:absenceId` | acts on Discord |
| DELETE | `…/absences/:absenceId` | reads Discord |
| GET | `…/absences/export` | reads Discord |

## `routes/dashboard/leadership/apiKeys.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/api-keys` | reads Discord |
| GET | `…/api-keys` | database |
| DELETE | `…/api-keys/:keyId` | reads Discord |

## `routes/dashboard/leadership/calls.ts`

6 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/calls` | database |
| POST | `…/calls` | acts on Discord |
| PATCH | `…/calls/:callId` | acts on Discord |
| DELETE | `…/calls/:callId` | acts on Discord |
| GET | `…/calls/config` | reads Discord |
| POST | `…/calls/config` | reads Discord |

## `routes/dashboard/leadership/meetings.ts`

5 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/meetings/:meetingId/rsvp` | acts on Discord |
| GET | `…/meetings` | database |
| POST | `…/meetings` | acts on Discord |
| PATCH | `…/meetings/:meetingId` | acts on Discord |
| DELETE | `…/meetings/:meetingId` | acts on Discord |

## `routes/dashboard/leadership/memberCaseLayouts.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/member-case-layout` | reads Discord |
| PUT | `…/member-case-layout` | reads Discord |

## `routes/dashboard/leadership/mentorReports.ts`

1 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/mentor-reports` | acts on Discord |

## `routes/dashboard/leadership/reminders.ts`

3 routes, 0 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/reminders` | database |
| POST | `…/reminders` | database |
| DELETE | `…/reminders/:reminderId` | database |

## `routes/dashboard/leadership/staff.ts`

51 routes, 22 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/staff/list-panels` | database |
| POST | `…/staff/list-panels` | acts on Discord |
| PATCH | `…/staff/list-panels/:panelId` | acts on Discord |
| DELETE | `…/staff/list-panels/:panelId` | reads Discord |
| GET | `…/staff/alerts` | database |
| GET | `…/staff/discord-members` | reads Discord |
| GET | `…/staff/members` | reads Discord |
| POST | `…/staff/members` | acts on Discord |
| GET | `…/staff/members/:userId` | database |
| GET | `…/staff/members/:userId/scorecard` | database |
| PATCH | `…/staff/members/:userId` | acts on Discord |
| POST | `…/staff/members/:userId/tutor` | reads Discord |
| GET | `…/staff/:staffUserId{[0-9]+}/notes` | database |
| POST | `…/staff/:staffUserId{[0-9]+}/notes` | acts on Discord |
| DELETE | `…/staff/:staffUserId{[0-9]+}/notes/:noteId` | reads Discord |
| GET | `…/staff/warnings` | reads Discord |
| POST | `…/staff/warnings` | acts on Discord |
| DELETE | `…/staff/warnings/:warningId` | reads Discord |
| POST | `…/staff/blacklist` | acts on Discord |
| DELETE | `…/staff/blacklist/:userId` | reads Discord |
| GET | `…/staff/roles` | database |
| POST | `…/staff/roles` | reads Discord |
| PATCH | `…/staff/roles/order` | reads Discord |
| PATCH | `…/staff/roles/:roleId` | reads Discord |
| DELETE | `…/staff/roles/:roleId` | reads Discord |
| GET | `…/staff/config` | database |
| PATCH | `…/staff/config` | reads Discord |
| GET | `…/staff/hierarchies` | database |
| POST | `…/staff/hierarchies` | acts on Discord |
| POST | `…/staff/hierarchies/separators/apply` | database |
| GET | `…/staff/hierarchies/schema` | reads Discord |
| GET | `…/staff/org-canvas` | database |
| PUT | `…/staff/org-canvas` | database |
| PATCH | `…/staff/hierarchies/:id` | acts on Discord |
| DELETE | `…/staff/hierarchies/:id` | acts on Discord |
| POST | `…/staff/hierarchies/:id/import-roles` | acts on Discord |
| POST | `…/staff/members/:userId/hierarchy-grade` | acts on Discord |
| DELETE | `…/staff/members/:userId/hierarchy-grade/:hierarchyId` | acts on Discord |
| GET | `…/staff/polls` | database |
| POST | `…/staff/polls` | acts on Discord |
| POST | `…/staff/polls/vote` | database |
| PATCH | `…/staff/polls/:pollId/close` | reads Discord |
| GET | `…/staff/resignations` | database |
| POST | `…/staff/resignations` | acts on Discord |
| PATCH | `…/staff/resignations/:resignationId` | acts on Discord |
| POST | `…/staff/resignations/:resignationId/ticket` | acts on Discord |
| GET | `…/staff/clearance-levels` | database |
| POST | `…/staff/clearance-levels` | reads Discord |
| PATCH | `…/staff/clearance-levels/:levelId` | reads Discord |
| DELETE | `…/staff/clearance-levels/:levelId` | reads Discord |
| PATCH | `…/staff/:staffUserId{[0-9]+}/clearances` | reads Discord |

## `routes/dashboard/leadership/tasks.ts`

4 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tasks` | database |
| POST | `…/tasks` | acts on Discord |
| PATCH | `…/tasks/:taskId` | reads Discord |
| DELETE | `…/tasks/:taskId` | reads Discord |

## `routes/dashboard/leadership/testingPeriods.ts`

3 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/testing-periods` | database |
| POST | `…/testing-periods` | acts on Discord |
| PATCH | `…/testing-periods/:periodId` | acts on Discord |

## `routes/dashboard/leadership/tutoring.ts`

19 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tutoring/overview` | database |
| GET | `…/tutoring/candidates` | database |
| GET | `…/tutoring/config` | database |
| PATCH | `…/tutoring/config` | database |
| GET | `…/tutoring/items` | database |
| POST | `…/tutoring/items` | reads Discord |
| DELETE | `…/tutoring/items/:itemId` | database |
| GET | `…/tutoring/apprentice-progress` | database |
| GET | `…/tutoring/tutor-dashboard` | database |
| POST | `…/tutoring/periods` | acts on Discord |
| GET | `…/tutoring/periods/:periodId` | database |
| PATCH | `…/tutoring/periods/:periodId` | database |
| DELETE | `…/tutoring/periods/:periodId` | database |
| POST | `…/tutoring/periods/:periodId/missions-board` | database |
| PUT | `…/tutoring/periods/:periodId/objectives/:itemId` | acts on Discord |
| POST | `…/tutoring/periods/:periodId/reports` | acts on Discord |
| POST | `…/tutoring/periods/:periodId/logs` | database |
| DELETE | `…/tutoring/periods/:periodId/grants` | database |
| POST | `…/tutoring/periods/:periodId/decision` | acts on Discord |

## `routes/dashboard/leadership/wellbeing.ts`

11 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/status` | reads Discord |
| GET | `…/wellbeing/config` | reads Discord |
| PUT | `…/wellbeing/config` | acts on Discord |
| POST | `…/wellbeing/access-review` | reads Discord |
| PUT | `…/wellbeing/board-columns` | reads Discord |
| PUT | `…/wellbeing/customization` | reads Discord |
| GET | `…/wellbeing/customization/sources` | reads Discord |
| POST | `…/wellbeing/customization/import` | reads Discord |
| GET | `…/wellbeing/alert-preview` | reads Discord |
| POST | `…/wellbeing/dissolution/cancel` | acts on Discord |
| GET | `…/wellbeing/journal` | reads Discord |

## `routes/dashboard/leadership/wellbeingBreakGlass.ts`

4 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/break-glass` | acts on Discord |
| POST | `…/wellbeing/break-glass/:logId/decide` | acts on Discord |
| POST | `…/wellbeing/break-glass/:logId/end` | acts on Discord |
| GET | `…/wellbeing/break-glass-logs` | reads Discord |

## `routes/dashboard/leadership/wellbeingCare.ts`

8 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/cases/:caseId/reporter-reply` | reads Discord |
| GET | `…/wellbeing/resources` | reads Discord |
| PUT | `…/wellbeing/resources` | reads Discord |
| POST | `…/wellbeing/cases/:caseId/send-resources` | acts on Discord |
| GET | `…/wellbeing/signals` | reads Discord |
| POST | `…/wellbeing/signals/:signalId/dismiss` | reads Discord |
| GET | `…/wellbeing/report-panel/templates` | reads Discord |
| POST | `…/wellbeing/report-panel` | acts on Discord |

## `routes/dashboard/leadership/wellbeingCaseItems.ts`

8 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/cases/:caseId/notes` | acts on Discord |
| PATCH | `…/wellbeing/cases/:caseId/notes/:noteId` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/attachments` | acts on Discord |
| DELETE | `…/wellbeing/cases/:caseId/attachments/:attachmentId` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/tasks` | reads Discord |
| POST | `…/wellbeing/cases/:caseId/plan` | reads Discord |
| PATCH | `…/wellbeing/cases/:caseId/tasks/:taskId` | reads Discord |
| DELETE | `…/wellbeing/cases/:caseId/tasks/:taskId` | reads Discord |

## `routes/dashboard/leadership/wellbeingCases.ts`

11 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/cases` | acts on Discord |
| GET | `…/wellbeing/cases/:caseId` | acts on Discord |
| POST | `…/wellbeing/cases` | reads Discord |
| POST | `…/wellbeing/cases/from-ticket` | acts on Discord |
| PATCH | `…/wellbeing/cases/:caseId` | acts on Discord |
| DELETE | `…/wellbeing/cases/:caseId` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/restore` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/extend` | reads Discord |
| POST | `…/wellbeing/cases/:caseId/export` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/purge-request` | acts on Discord |
| POST | `…/wellbeing/cases/:caseId/purge` | acts on Discord |

## `routes/dashboard/leadership/wellbeingNetwork.ts`

5 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/network/pool` | reads Discord |
| PUT | `…/wellbeing/cases/:caseId/network-referent` | acts on Discord |
| GET | `…/wellbeing/network/cases` | reads Discord |
| GET | `…/wellbeing/network/cases/:caseId` | reads Discord |
| POST | `…/wellbeing/network/cases/:caseId/notes` | acts on Discord |

## `routes/dashboard/leadership/wellbeingProfiles.ts`

6 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/profiles` | reads Discord |
| GET | `…/wellbeing/profiles/:subjectUserId` | acts on Discord |
| PUT | `…/wellbeing/profiles/:subjectUserId/tags` | reads Discord |
| POST | `…/wellbeing/profiles/:subjectUserId/notes` | reads Discord |
| POST | `…/wellbeing/profiles/:subjectUserId/notes/:noteId/extend` | reads Discord |
| DELETE | `…/wellbeing/profiles/:subjectUserId/notes/:noteId` | reads Discord |

## `routes/dashboard/leadership/wellbeingWorkload.ts`

4 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/agenda` | reads Discord |
| GET | `…/wellbeing/stats` | reads Discord |
| GET | `…/wellbeing/team` | reads Discord |
| GET | `…/wellbeing/assignee-suggestion` | reads Discord |

## `routes/dashboard/lotteries.ts`

14 routes, 13 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/lotteries` | reads Discord |
| GET | `…/lotteries/overview` | reads Discord |
| GET | `…/lotteries/:lotteryId/stats` | reads Discord |
| GET | `…/lotteries/:lotteryId/members/:userId` | database |
| POST | `…/lotteries` | reads Discord |
| PUT | `…/lotteries/:lotteryId` | acts on Discord |
| DELETE | `…/lotteries/:lotteryId` | database |
| POST | `…/lotteries/:lotteryId/publish` | acts on Discord |
| POST | `…/lotteries/:lotteryId/draw` | acts on Discord |
| POST | `…/lotteries/:lotteryId/cancel` | acts on Discord |
| POST | `…/lotteries/:lotteryId/retry-prizes` | acts on Discord |
| POST | `…/lotteries/:lotteryId/requests/:requestId/${decision}` | acts on Discord |
| POST | `…/lotteries/:lotteryId/winners/:winnerId/delivered` | database |
| POST | `…/lotteries/:lotteryId/winners/:winnerId/reroll` | acts on Discord |

## `routes/dashboard/marketplace.ts`

1 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/marketplace` | reads Discord |

## `routes/dashboard/mcp.ts`

5 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/mcp-logs` | database |
| GET | `…/mcp-keys` | database |
| POST | `…/mcp-keys` | database |
| GET | `…/mcp-keys/:keyId/direct-url` | database |
| DELETE | `…/mcp-keys/:keyId` | database |

## `routes/dashboard/memberProfile.ts`

2 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/members/:userId/summary` | database |
| GET | `…/members/:userId/timeline` | database |

## `routes/dashboard/members.ts`

20 routes, 26 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/linked-accounts` | database |
| PATCH | `…/linked-accounts/:id` | acts on Discord |
| DELETE | `…/linked-accounts/:id` | acts on Discord |
| GET | `…/detections` | acts on Discord |
| GET | `…/detections/:userId` | reads Discord |
| POST | `…/detections/:userId/link` | database |
| POST | `…/detections/:userId/dismiss` | database |
| POST | `…/detections/:userId/restore` | database |
| POST | `…/detections/scan` | acts on Discord |
| GET | `…/members/identities` | reads Discord |
| GET | `…/members/search` | reads Discord |
| GET | `…/members/:userId` | acts on Discord |
| POST | `…/members/:userId/link` | database |
| DELETE | `…/members/:userId/link/:targetId` | database |
| POST | `…/members/:userId/actions` | acts on Discord |
| PATCH | `…/members/:userId/note` | reads Discord |
| GET | `…/invitations` | reads Discord |
| POST | `…/invitations/suspended-inviters` | acts on Discord |
| DELETE | `…/invitations/suspended-inviters/:userId` | reads Discord |
| POST | `…/invitations/inviters/:userId/purge` | acts on Discord |

## `routes/dashboard/messageLogs.ts`

6 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/message-logs/search` | in Rust |
| GET | `…/message-logs/channels` | in Rust |
| GET | `…/message-logs/stats` | in Rust |
| PATCH | `…/message-logs/config` | in Rust |
| DELETE | `…/message-logs` | in Rust |
| DELETE | `…/message-logs/:id` | in Rust |

## `routes/dashboard/migration.ts`

4 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/migration` | reads Discord |
| POST | `…/migration/apply` | acts on Discord |
| POST | `…/migration/inspect` | reads Discord |
| POST | `…/migration/assign` | reads Discord |

## `routes/dashboard/modules/auto-thread-panels.ts`

5 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/auto-thread/panels` | reads Discord |
| POST | `…/auto-thread/panels` | database |
| PUT | `…/auto-thread/panels/:id` | acts on Discord |
| POST | `…/auto-thread/panels/:id/publish` | acts on Discord |
| DELETE | `…/auto-thread/panels/:id` | reads Discord |

## `routes/dashboard/modules/auto-thread.ts`

8 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/auto-thread/configs` | database |
| POST | `…/auto-thread/configs` | reads Discord |
| POST | `…/auto-thread/configs/reorder` | database |
| PUT | `…/auto-thread/configs/:id` | reads Discord |
| POST | `…/auto-thread/configs/:id/duplicate` | database |
| DELETE | `…/auto-thread/configs/:id` | database |
| GET | `…/auto-thread` | database |
| PATCH | `…/auto-thread` | reads Discord |

## `routes/dashboard/modules/banned-words.ts`

4 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/banned-words` | database |
| POST | `…/banned-words` | reads Discord |
| PATCH | `…/banned-words/:wordId` | database |
| DELETE | `…/banned-words/:wordId` | reads Discord |

## `routes/dashboard/modules/channels-management.ts`

13 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channels-management/by-channel` | reads Discord |
| PATCH | `…/channels-management/by-channel/:channelId` | reads Discord |
| PATCH | `…/channels-management/channel/:channelId` | acts on Discord |
| DELETE | `…/channels-management/channel/:channelId` | acts on Discord |
| POST | `…/channels-management/rescan-stats` | database |
| GET | `…/channels-management/sticky` | database |
| POST | `…/channels-management/sticky` | reads Discord |
| DELETE | `…/channels-management/sticky/:channelId` | reads Discord |
| POST | `…/channels-management/sticky/:channelId/repost` | database |
| GET | `…/channels-management/temp-voice/channels` | reads Discord |
| PATCH | `…/channels-management/temp-voice/channels/:channelId` | acts on Discord |
| GET | `…/channels-management` | database |
| PATCH | `…/channels-management` | acts on Discord |

## `routes/dashboard/modules/command-access.ts`

1 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/command-access` | reads Discord |

## `routes/dashboard/modules/emoji-bans.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/emoji-bans` | reads Discord |
| POST | `…/emoji-bans` | database |
| DELETE | `…/emoji-bans/:id` | database |
| GET | `…/emoji-bans/search` | reads Discord |
| GET | `…/emoji-bans/sources/:sourceId` | reads Discord |

## `routes/dashboard/modules/import.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/import` | reads Discord |

## `routes/dashboard/modules/logs.ts`

3 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/logs/event-configs` | database |
| PUT | `…/logs/event-configs` | reads Discord |
| POST | `…/logs/event-configs/:eventType/test` | acts on Discord |

## `routes/dashboard/modules/management.ts`

2 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/management/features/:featureKey/role-access` | reads Discord |
| PUT | `…/management/features/:featureKey/key-access` | reads Discord |

## `routes/dashboard/modules/modules.ts`

2 routes, 13 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/modules/stats` | reads Discord |
| PUT | `…/modules/:moduleId` | in Rust |

## `routes/dashboard/modules/news.ts`

7 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/news` | database |
| POST | `…/news` | acts on Discord |
| PATCH | `…/news/:articleId` | acts on Discord |
| DELETE | `…/news/:articleId` | reads Discord |
| GET | `…/news/category-configs` | database |
| POST | `…/news/category-configs` | reads Discord |
| DELETE | `…/news/category-configs/:id` | reads Discord |

## `routes/dashboard/modules/nickname-moderation.ts`

2 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/nickname-moderation` | database |
| PATCH | `…/nickname-moderation` | reads Discord |

## `routes/dashboard/modules/notifications.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/notifications/features` | database |
| PATCH | `…/notifications/features/:featureKey` | reads Discord |
| PUT | `…/notifications` | reads Discord |

## `routes/dashboard/modules/presets.ts`

1 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/presets` | in Rust |

## `routes/dashboard/modules/regulation.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/regulation/articles` | reads Discord |
| PATCH | `…/regulation/articles/reorder` | reads Discord |
| PATCH | `…/regulation/articles/:articleId` | reads Discord |
| DELETE | `…/regulation/articles/:articleId` | reads Discord |
| POST | `…/regulation/publish` | acts on Discord |

## `routes/dashboard/modules/sanctions.ts`

13 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/sanctions/tables` | reads Discord |
| POST | `…/sanctions/bulk` | reads Discord |
| DELETE | `…/sanctions/:sanctionId` | reads Discord |
| GET | `…/sanctions/deleted` | database |
| POST | `…/sanctions/deleted/:deletionId/restore` | reads Discord |
| POST | `…/sanctions/import` | reads Discord |
| POST | `…/sanctions/evidence-files` | database |
| GET | `…/sanctions/evidence-files/:reportId/signed-url` | database |
| DELETE | `…/sanctions/evidence-files/:reportId` | database |
| POST | `…/sanctions/reports` | reads Discord |
| PATCH | `…/sanctions/reports/:reportId` | reads Discord |
| GET | `…/sanctions/reports/discord-messages` | reads Discord |
| POST | `…/sanctions/reports/discord-transcripts` | reads Discord |

## `routes/dashboard/modules/server-template.ts`

4 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/server-template` | reads Discord |
| POST | `…/server-template/apply` | acts on Discord |
| POST | `…/server-template/channel` | acts on Discord |
| POST | `…/server-template/roles` | acts on Discord |

## `routes/dashboard/modules/social-follows.ts`

9 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/social-follows` | database |
| POST | `…/social-follows/youtube` | reads Discord |
| DELETE | `…/social-follows/youtube/:followId` | reads Discord |
| POST | `…/social-follows/twitch` | reads Discord |
| DELETE | `…/social-follows/twitch/:followId` | reads Discord |
| POST | `…/social-follows/github` | reads Discord |
| DELETE | `…/social-follows/github/:followId` | reads Discord |
| POST | `…/social-follows/huggingface` | reads Discord |
| DELETE | `…/social-follows/huggingface/:followId` | reads Discord |

## `routes/dashboard/modules/starboard.ts`

4 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/starboard` | reads Discord |
| GET | `…/starboard/entries` | reads Discord |
| PATCH | `…/starboard` | reads Discord |
| POST | `…/starboard/entries/:entryId/:action` | acts on Discord |

## `routes/dashboard/modules/tag-automod.ts`

7 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tag-automod` | reads Discord |
| PATCH | `…/tag-automod` | database |
| GET | `…/tag-automod/search` | database |
| POST | `…/tag-automod/rules` | database |
| GET | `…/tag-automod/events` | database |
| POST | `…/tag-automod/rescan` | acts on Discord |
| POST | `…/tag-automod/scan` | reads Discord |

## `routes/dashboard/modules/template.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/template` | reads Discord |

## `routes/dashboard/modules/ticketHelpdesk.ts`

5 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tickets/stats` | database |
| GET | `…/tickets/agents` | reads Discord |
| PATCH | `…/tickets/:ticketId/properties` | reads Discord |
| POST | `…/tickets/:ticketId/:decision{approve/reject}` | acts on Discord |
| POST | `…/tickets/:ticketId/assign` | acts on Discord |

## `routes/dashboard/modules/tickets.ts`

26 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tickets/config` | database |
| GET | `…/tickets/transcripts` | database |
| GET | `…/tickets/transcripts/:transcriptId` | database |
| DELETE | `…/tickets/transcripts/:transcriptId` | database |
| PATCH | `…/tickets/config` | database |
| POST | `…/tickets/config/send-embed` | database |
| POST | `…/tickets/config/setup` | reads Discord |
| GET | `…/tickets/macros` | database |
| POST | `…/tickets/macros` | database |
| PATCH | `…/tickets/macros/:macroId` | database |
| DELETE | `…/tickets/macros/:macroId` | database |
| GET | `…/tickets/blacklist` | reads Discord |
| POST | `…/tickets/blacklist` | reads Discord |
| DELETE | `…/tickets/blacklist/:userId` | reads Discord |
| POST | `…/tickets/import/:step{scan/apply}` | reads Discord |
| GET | `…/tickets` | reads Discord |
| GET | `…/tickets/:ticketId` | reads Discord |
| POST | `…/tickets/:ticketId/message` | acts on Discord |
| POST | `…/tickets/:ticketId/claim` | reads Discord |
| POST | `…/tickets/:ticketId/close` | database |
| POST | `…/tickets/:ticketId/reopen` | acts on Discord |
| POST | `…/tickets/:ticketId/rename` | database |
| POST | `…/tickets/:ticketId/restore` | database |
| POST | `…/tickets/:ticketId/:archiveAction{archive/unarchive}` | database |
| POST | `…/tickets/:ticketId/:lockAction{lock/unlock}` | database |
| POST | `…/tickets/:ticketId/delete` | acts on Discord |

## `routes/dashboard/modules/verification.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/verification` | database |
| PATCH | `…/verification` | reads Discord |

## `routes/dashboard/notificationInbox.ts`

6 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/dashboard/notifications/preferences` | in Rust |
| PUT | `/api/dashboard/notifications/preferences` | in Rust |
| POST | `/api/dashboard/notifications/read-all` | in Rust |
| GET | `/api/dashboard/notifications` | in Rust |
| PATCH | `/api/dashboard/notifications/:id` | in Rust |
| DELETE | `/api/dashboard/notifications/:id` | in Rust |

## `routes/dashboard/outgoingWebhooks.ts`

10 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/outgoing-webhooks` | database |
| POST | `…/outgoing-webhooks` | database |
| PATCH | `…/outgoing-webhooks/:webhookId` | database |
| DELETE | `…/outgoing-webhooks/:webhookId` | database |
| GET | `…/outgoing-webhooks/:webhookId/secret` | database |
| POST | `…/outgoing-webhooks/:webhookId/rotate-secret` | database |
| POST | `…/outgoing-webhooks/:webhookId/test` | acts on Discord |
| GET | `…/outgoing-webhooks/:webhookId/deliveries` | database |
| GET | `…/outgoing-webhooks/:webhookId/deliveries/:deliveryId` | database |
| POST | `…/outgoing-webhooks/:webhookId/deliveries/:deliveryId/redeliver` | acts on Discord |

## `routes/dashboard/predictions.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/predictions` | reads Discord |

## `routes/dashboard/publicTheme.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/public-theme` | database |
| PUT | `…/public-theme` | reads Discord |

## `routes/dashboard/pulse.ts`

2 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/pulse` | reads Discord |
| POST | `…/pulse/refresh` | reads Discord |

## `routes/dashboard/quests.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/quests` | in Rust |
| POST | `…/quests` | in Rust |
| PATCH | `…/quests/:questId` | in Rust |
| DELETE | `…/quests/:questId` | in Rust |

## `routes/dashboard/raidProtection.ts`

19 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/raid-protection/other-servers` | acts on Discord |
| GET | `…/raid-protection` | database |
| PATCH | `…/raid-protection` | reads Discord |
| POST | `…/raid-protection/raidmode` | acts on Discord |
| POST | `…/raid-protection/:sub{joinlock/dmlock}` | reads Discord |
| POST | `…/raid-protection/invite-emergency` | reads Discord |
| GET | `…/raid-protection/reports` | database |
| POST | `…/raid-protection/reports/:id/decision` | database |
| GET | `…/raid-protection/invite-requests` | database |
| POST | `…/raid-protection/invite-requests/:id/decision` | acts on Discord |
| GET | `…/raid-protection/spam` | database |
| PATCH | `…/raid-protection/spam` | reads Discord |
| GET | `…/raid-protection/spam/samples` | database |
| POST | `…/raid-protection/spam/samples/:id/decision` | reads Discord |
| GET | `…/raid-protection/lineage/:userId` | database |
| POST | `…/raid-protection/lineage/:userId/quarantine` | acts on Discord |
| GET | `…/raid-protection/audit` | reads Discord |
| POST | `…/raid-protection/audit/fix` | acts on Discord |
| POST | `…/raid-protection/audit/fix-all` | acts on Discord |

## `routes/dashboard/ranked.ts`

17 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/ranked` | reads Discord |
| PATCH | `…/ranked/config` | database |
| POST | `…/ranked/ladder/impact` | database |
| GET | `…/ranked/leaderboard` | reads Discord |
| GET | `…/ranked/global` | reads Discord |
| GET | `…/ranked/members/:userId` | reads Discord |
| POST | `…/ranked/members/:userId/adjust` | acts on Discord |
| POST | `…/ranked/announce-channel` | acts on Discord |
| POST | `…/ranked/tier-roles/provision` | acts on Discord |
| DELETE | `…/ranked/tier-roles` | acts on Discord |
| GET | `…/ranked/tier-roles/sync` | database |
| POST | `…/ranked/tier-roles/sync` | acts on Discord |
| GET | `…/ranked/events` | database |
| POST | `…/ranked/events` | database |
| DELETE | `…/ranked/events/:eventId` | database |
| GET | `…/ranked/decay/preview` | database |
| POST | `…/ranked/decay/run` | acts on Discord |

## `routes/dashboard/recruitment.ts`

10 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/recruitment/candidatures` | acts on Discord |
| GET | `…/recruitment/panels` | database |
| POST | `…/recruitment/panels` | acts on Discord |
| PATCH | `…/recruitment/panels/:panelId` | acts on Discord |
| DELETE | `…/recruitment/panels/:panelId` | reads Discord |
| GET | `…/recruitment/candidatures` | database |
| PATCH | `…/recruitment/config` | database |
| PATCH | `…/recruitment/candidatures/:candidatureId` | acts on Discord |
| DELETE | `…/recruitment/candidatures/:candidatureId` | database |
| GET | `…/recruitment/tutors` | database |

## `routes/dashboard/recruitmentForms.ts`

9 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/recruitment/forms` | database |
| POST | `…/recruitment/forms` | database |
| GET | `…/recruitment/forms/templates` | database |
| GET | `…/recruitment/forms/:formId` | database |
| PATCH | `…/recruitment/forms/:formId` | database |
| DELETE | `…/recruitment/forms/:formId` | database |
| POST | `…/recruitment/forms/:formId/regenerate-key` | database |
| GET | `…/recruitment/forms/:formId/script` | database |
| GET | `…/recruitment/forms/:formId/responses` | database |

## `routes/dashboard/reputation.ts`

7 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/reputation` | reads Discord |
| GET | `…/reputation/votes` | reads Discord |
| PATCH | `…/reputation/config` | reads Discord |
| DELETE | `…/reputation/votes/:userId` | acts on Discord |
| GET | `…/reputation/members/:userId` | reads Discord |
| POST | `…/reputation/adjustments` | acts on Discord |
| POST | `…/reputation/reset` | acts on Discord |

## `routes/dashboard/satisfaction.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/satisfaction` | reads Discord |
| GET | `…/satisfaction/staff/:staffId/reviews` | reads Discord |
| GET | `…/satisfaction/trend` | reads Discord |
| GET | `…/satisfaction/reviews` | reads Discord |

## `routes/dashboard/schedules.ts`

5 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/schedules` | database |
| POST | `…/schedules` | acts on Discord |
| PATCH | `…/schedules/:scheduleId` | acts on Discord |
| DELETE | `…/schedules/:scheduleId` | acts on Discord |
| POST | `…/schedules/:scheduleId/run` | acts on Discord |

## `routes/dashboard/seasons.ts`

8 routes, 12 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/seasons` | reads Discord |
| POST | `…/seasons` | acts on Discord |
| PATCH | `…/seasons/:seasonId` | acts on Discord |
| DELETE | `…/seasons/:seasonId` | database |
| POST | `…/seasons/:seasonId/start` | acts on Discord |
| POST | `…/seasons/:seasonId/end` | acts on Discord |
| POST | `…/seasons/:seasonId/rewards/retry` | acts on Discord |
| GET | `…/seasons/:seasonId/leaderboard` | reads Discord |

## `routes/dashboard/setup.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/setup` | in Rust |

## `routes/dashboard/simulation.ts`

8 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/simulation` | database |
| PATCH | `…/simulation/config` | database |
| GET | `…/simulation/sessions` | database |
| GET | `…/simulation/sessions/:sessionId` | database |
| POST | `…/simulation/scenarios` | database |
| PUT | `…/simulation/scenarios/:scenarioId` | database |
| DELETE | `…/simulation/scenarios/:scenarioId` | database |
| PATCH | `…/simulation/scenarios` | database |

## `routes/dashboard/staffServer.ts`

8 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/staff-server` | reads Discord |
| POST | `…/staff-server` | acts on Discord |
| GET | `…/staff-server/channels` | reads Discord |
| PATCH | `…/staff-server/:linkId` | database |
| DELETE | `…/staff-server/:linkId` | database |
| POST | `…/staff-server/:linkId/mappings` | reads Discord |
| DELETE | `…/staff-server/:linkId/mappings/:mappingId` | database |
| POST | `…/staff-server/:linkId/sync` | acts on Discord |

## `routes/dashboard/suggestions.ts`

7 routes, 15 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/suggestions` | reads Discord |
| GET | `…/suggestions/list` | reads Discord |
| GET | `…/suggestions/:suggestionId/voters` | reads Discord |
| PATCH | `…/suggestions/config` | acts on Discord |
| POST | `…/suggestions/:suggestionId/resolve` | acts on Discord |
| DELETE | `…/suggestions/:suggestionId` | acts on Discord |
| POST | `…/suggestions/refresh` | acts on Discord |

## `routes/dashboard/telemetry.ts`

2 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/dashboard/telemetry` | in Rust |
| ALL | `/api/dashboard/telemetry` | database |

## `routes/dashboard/tournaments.ts`

22 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tournaments` | reads Discord |
| GET | `…/tournaments/:tournamentId` | reads Discord |
| POST | `…/tournaments` | reads Discord |
| PATCH | `…/tournaments/:tournamentId` | acts on Discord |
| DELETE | `…/tournaments/:tournamentId` | reads Discord |
| POST | `…/tournaments/:tournamentId/publish` | acts on Discord |
| POST | `…/tournaments/:tournamentId/start` | acts on Discord |
| POST | `…/tournaments/:tournamentId/reopen` | acts on Discord |
| POST | `…/tournaments/:tournamentId/cancel` | acts on Discord |
| POST | `…/tournaments/:tournamentId/entrants` | acts on Discord |
| POST | `…/tournaments/:tournamentId/entrants/bulk` | acts on Discord |
| PUT | `…/tournaments/:tournamentId/entrants/:entrantId/withdrawn` | acts on Discord |
| POST | `…/tournaments/:tournamentId/entrants/:entrantId/members` | acts on Discord |
| DELETE | `…/tournaments/:tournamentId/entrants/:entrantId/members/:userId` | acts on Discord |
| PUT | `…/tournaments/:tournamentId/entrants/order` | acts on Discord |
| PATCH | `…/tournaments/:tournamentId/entrants/:entrantId` | acts on Discord |
| DELETE | `…/tournaments/:tournamentId/entrants/:entrantId` | acts on Discord |
| PUT | `…/tournaments/:tournamentId/results/:phase/:stage/:round/:position` | database |
| DELETE | `…/tournaments/:tournamentId/results/:phase/:stage/:round/:position` | database |
| PUT | `…/tournaments/:tournamentId/schedule/:phase/:stage/:round/:position` | acts on Discord |
| GET | `…/tournaments/:tournamentId/history` | reads Discord |
| POST | `…/tournaments/:tournamentId/history/:changeId/undo` | acts on Discord |

## `routes/dashboard/updates.ts`

5 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/patch-notes` | in Rust |
| PUT | `…/patch-notes` | in Rust |
| GET | `/api/dashboard/updates` | in Rust |
| POST | `/api/dashboard/updates/:id/vote` | in Rust |
| POST | `/api/dashboard/updates/:id/feedback` | in Rust |

## `routes/dashboard/visionRoutes.ts`

12 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/raid-protection/jail/provision` | acts on Discord |
| GET | `…/raid-protection/jail/members` | database |
| GET | `…/raid-protection/vision` | database |
| GET | `…/raid-protection/vision/blocks` | database |
| POST | `…/raid-protection/vision/lists` | database |
| PATCH | `…/raid-protection/vision/lists/:id` | database |
| DELETE | `…/raid-protection/vision/lists/:id` | database |
| GET | `…/raid-protection/vision/images` | database |
| POST | `…/raid-protection/vision/images` | database |
| PATCH | `…/raid-protection/vision/images/:id` | database |
| DELETE | `…/raid-protection/vision/images/:id` | database |
| POST | `…/raid-protection/vision/reviews/:id` | acts on Discord |

## `routes/dashboard/welcomeExperiments.ts`

8 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/welcome-experiments` | database |
| POST | `…/welcome-experiments` | database |
| GET | `…/welcome-experiments/:experimentId/results` | database |
| PATCH | `…/welcome-experiments/:experimentId` | database |
| POST | `…/welcome-experiments/:experimentId/start` | database |
| POST | `…/welcome-experiments/:experimentId/stop` | database |
| POST | `…/welcome-experiments/:experimentId/ship` | database |
| DELETE | `…/welcome-experiments/:experimentId` | database |

## `routes/dashboard/widget.ts`

6 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/widget` | database |
| POST | `…/widget/rotate-token` | database |
| POST | `…/widget/activate` | acts on Discord |
| POST | `…/widget/deactivate` | acts on Discord |
| POST | `…/widget/refresh` | acts on Discord |
| POST | `…/widget/refresh-all` | acts on Discord |

## `routes/dashboard/workflows.ts`

10 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/workflows/executions` | database |
| GET | `…/workflows/executions/:executionId` | database |
| POST | `…/workflows/validate` | database |
| POST | `…/workflows/test` | acts on Discord |
| GET | `…/workflows` | database |
| POST | `…/workflows` | database |
| GET | `…/workflows/:workflowId` | database |
| PUT | `…/workflows/:workflowId` | database |
| POST | `…/workflows/:workflowId/toggle` | database |
| DELETE | `…/workflows/:workflowId` | database |

## `routes/error.ts`

1 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/report-error` | acts on Discord |

## `routes/feedback.ts`

6 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/report-feedback` | acts on Discord |
| GET | `/api/feedback/mine` | database |
| GET | `/api/feedback/:id` | database |
| POST | `/api/feedback/:id/messages` | acts on Discord |
| GET | `/api/admin/feedback` | database |
| POST | `/api/admin/feedback/:id/status` | acts on Discord |

## `routes/user.ts`

13 routes, 22 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/me` | in Rust |
| GET | `/api/user/rank-card` | database |
| PUT | `/api/user/rank-card` | database |
| POST | `/api/user/rank-card/preview` | database |
| GET | `/api/user/servers` | in Rust |
| GET | `/api/user/guilds` | in Rust |
| GET | `/api/user/me/birthdays` | reads Discord |
| PUT | `/api/user/me/birthdays/:guildId` | reads Discord |
| DELETE | `/api/user/me/birthdays/:guildId` | database |
| GET | `/api/user/me/tournaments` | reads Discord |
| GET | `/api/user/me/tickets` | reads Discord |
| GET | `/api/user/me/tickets/:ticketId` | reads Discord |
| POST | `/api/user/me/tickets/:ticketId/reply` | acts on Discord |

## `routes/wrapped.ts`

12 routes, 45 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/wrapped/guilds/:guildId/status` | in Rust |
| GET | `/api/user/wrapped/status` | database |
| GET | `/api/user/wrapped/guilds/:guildId/reactions` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/me` | reads Discord |
| GET | `/api/user/wrapped/global` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/server` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/staff` | reads Discord |
| POST | `/api/user/wrapped/guilds/:guildId/me/share` | reads Discord |
| DELETE | `/api/user/wrapped/guilds/:guildId/me/share` | database |
| PUT | `/api/user/wrapped/guilds/:guildId/visibility` | reads Discord |
| GET | `/api/public/wrapped/share/:token` | database |
| GET | `/api/public/wrapped/server/:guildId` | reads Discord |

## `routes/wrappedAnnounce.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/wrapped/guilds/:guildId/announce` | database |
| PUT | `/api/user/wrapped/guilds/:guildId/announce` | reads Discord |

## `routes/wrappedDiscord.ts`

5 routes, 22 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/wrapped/share/discord/targets` | acts on Discord |
| POST | `/api/user/wrapped/share/discord/send` | acts on Discord |
| POST | `/api/user/wrapped/share/discord/dm` | acts on Discord |
| GET | `/api/user/wrapped/share/discord/webhook/start` | reads Discord |
| GET | `/api/user/wrapped/share/discord/webhook/callback` | acts on Discord |
