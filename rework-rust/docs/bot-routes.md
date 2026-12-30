# Routes of the bot

Written by a script that reads `apps/bot/src/api`; the MCP tools and the branches of
`routes/admin.ts`, which reads its path by hand, are not listed. What a route needs is
found by following the functions it calls, four calls deep: a first idea to check when
a route is ported.

- **reads Discord** (30): also names, roles or channels the bot holds in memory.
- **acts on Discord** (30): sends, changes or deletes something there.
- **bot memory** (8): asks Discord nothing, but reads or must empty what only the bot's
  process holds: the queue of AegisAI, the images Kotbo Vision compares, the role passes under way,
  the MCP connections, the automatic refusal of applications.
- **draws an image** (12): the database, then an image drawn with `@napi-rs/canvas`: no
  crate here draws.
- **other** (8): a paid or outside service, or a part of the bot to write first: AegisAI for
  `aegis/test`, Anthropic for `leveling/import/extract`, the Tower's fights for `tower/simulate`,
  YouTube, Twitch and GitHub, with the bot's keys, for what `social-follows` adds;
  `backups/import` waits for a decision; `/api/admin` is the catch-all of `routes/admin.ts`, whose
  branches aren't listed.
- **in Rust** (4): answered by Rust, and still in the bot, because Rust hands it some cases (an AVIF image sent to a website) or a page of Rust asks the bot for it.
- **in Rust only** (1017): the bot no longer has the route: it was removed between 2026-12-28 and 2026-12-30, with the services nothing else read.

Also removed from the bot on 2026-12-30, answered in Rust only, and missing from the tables because
the script didn't see how they were declared: `/api/branding`, `/health/db`, `/health/redis`,
`GET /api/public/feature-pages`, `GET` and `PATCH /api/public/profile/:userId`,
`POST /api/verify/:guildId/deploy`; in a server's dashboard, `economy/titles/:titleId/owners`,
`invitations/:code` and what is under it, `raid-protection/shield` and what is under it,
`GET language`, and of the billing its status, `alert`, `portal` and `staff-access`.

Answered in Rust only, the bot has no such route, and not counted above:
`GET /api/dashboard/guilds/{guild_id}/members/live-counts`, how many members are online, idle,
not to be disturbed or in voice, and how many bots there are (`src/guild/members/live_counts.rs`).

## `hono/routes/adminSites.ts`

7 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/admin/sites` | in Rust only |
| GET | `/api/admin/sites/reports` | in Rust only |
| PATCH | `/api/admin/sites/reports/:reportId` | in Rust only |
| POST | `/api/admin/sites/:siteId/suspend` | in Rust only |
| POST | `/api/admin/sites/:siteId/unsuspend` | in Rust only |
| GET | `/api/admin/sites/templates` | in Rust only |
| POST | `/api/admin/sites/templates/:templateId/hidden` | in Rust only |

## `hono/routes/auth.ts`

7 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/auth/discord/login` | in Rust only |
| GET | `/api/auth/discord/widget-login` | in Rust only |
| GET | `/api/auth/discord/callback` | in Rust |
| GET | `/api/auth/session` | in Rust only |
| POST | `/api/auth/migrate` | in Rust only |
| POST | `/api/auth/logout` | in Rust only |
| POST | `/api/auth/discord/token-exchange` | in Rust only |

## `hono/routes/billing.ts`

7 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/billing/webhook` | acts on Discord |
| GET | `${GUARDED}/network` | in Rust only |
| POST | `${GUARDED}/network` | in Rust only |
| POST | `${GUARDED}/network/guilds` | reads Discord |
| DELETE | `${GUARDED}/network/guilds/:targetGuildId` | in Rust only |
| GET | `/api/dashboard/billing/overview` | in Rust only |
| POST | `/api/dashboard/billing/owned/:guildId/portal` | in Rust only |

## `hono/routes/config.ts`

1 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/internal/custom-domains/traefik` | in Rust only |

## `hono/routes/public/embedWidgets.ts`

1 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/widgets/:guildId/embed` | in Rust only |

## `hono/routes/public/funnel.ts`

1 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/public/funnel` | in Rust only |

## `hono/routes/public/invite.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/robots.txt` | in Rust only |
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
| GET | `/api/og/wrapped/launch.png` | draws an image |
| GET | `/api/og/wrapped/:file` | draws an image |
| GET | `/api/og/wrapped/server/:file` | draws an image |
| GET | `/api/og/wrapped/:token/card/:file` | draws an image |
| GET | `/api/og/wrapped/:token/slide/:file` | draws an image |
| GET | `/api/og/wrapped/server/:guildId/card/:file` | draws an image |
| GET | `/api/og/wrapped/server/:guildId/slide/:file` | draws an image |
| GET | `/w/:token` | reads Discord |
| GET | `/w/s/:guildId` | reads Discord |

## `hono/routes/public/planningCalendar.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/planning/:file` | in Rust only |

## `hono/routes/public/publicCommunity.ts`

12 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/guilds/:guildId/theme` | in Rust only |
| GET | `/api/public/guilds/:guildId/leveling` | in Rust only |
| GET | `/api/public/guilds/:guildId/ranked` | in Rust only |
| GET | `/api/public/guilds/:guildId/giveaways` | in Rust only |
| GET | `/api/public/guilds/:guildId/giveaways/:giveawayId` | in Rust only |
| GET | `/api/public/guilds/:guildId/lotteries` | in Rust only |
| GET | `/api/public/guilds/:guildId/lotteries/:lotteryId` | in Rust only |
| GET | `/api/public/guilds/:guildId/brackets/:tournamentId` | in Rust only |
| GET | `/api/public/guilds/:guildId/tournaments/:eventId` | in Rust only |
| GET | `/api/public/guilds/:guildId/quizzes/:eventId` | in Rust only |
| POST | `/api/public/guilds/:guildId/quizzes/:eventId/answer` | in Rust only |
| GET | `/api/public/transcripts/:transcriptId/access` | in Rust only |

## `hono/routes/public/publicFiles.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/transcripts/:transcriptId` | in Rust only |
| GET | `/api/public/sanction-evidence/:fileId` | in Rust only |

## `hono/routes/public/publicForms.ts`

7 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/forms/:formId` | in Rust only |
| POST | `/api/public/forms/:formId/submit` | in Rust only |
| GET | `/api/public/custom-forms/:formId` | in Rust only |
| POST | `/api/public/custom-forms/:formId/submit` | in Rust only |
| GET | `/api/public/appeal/:guildId` | in Rust only |
| POST | `/api/public/appeal/:guildId/submit` | in Rust only |
| POST | `/api/public/appeal/:guildId/info-response` | in Rust only |

## `hono/routes/public/publicMisc.ts`

10 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/broadcast-media/:token` | in Rust only |
| GET | `/.well-known/oauth-authorization-server` | in Rust only |
| GET | `/.well-known/openid-configuration` | in Rust only |
| GET | `/.well-known/oauth-protected-resource` | in Rust only |
| GET | `/.well-known/oauth-protected-resource/api/mcp/:guildId` | in Rust only |
| GET | `/.well-known/oauth-authorization-server/api/mcp/:guildId` | in Rust only |
| GET | `/.well-known/openid-configuration/api/mcp/:guildId` | in Rust only |
| GET | `/api/public/profile/:userId/activity-image` | draws an image |
| GET | `/api/public/rss/:guildId/:category?/:subcategory?` | in Rust only |
| GET | `/api/public/guilds/:guildId/news` | in Rust only |

## `hono/routes/public/publicRpgClans.ts`

3 routes, 18 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/guilds/:guildId/rpg` | in Rust only |
| GET | `/api/public/guilds/:guildId/clans/search` | in Rust only |
| GET | `/api/public/guilds/:guildId/clans` | in Rust only |

## `hono/routes/public/publicShop.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/shop/:guildId` | in Rust only |

## `hono/routes/public/publicTickets.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/tickets/:guildId/info` | in Rust only |
| POST | `/api/public/tickets/:guildId` | in Rust only |
| GET | `/api/public/tickets/track/:token` | in Rust only |
| POST | `/api/public/tickets/track/:token/reply` | in Rust only |
| POST | `/api/public/tickets/:guildId/inbound-email` | in Rust only |

## `hono/routes/public/siteApi.ts`

12 routes, 35 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site/redirect` | in Rust only |
| GET | `/api/site/:siteId/forum/fragment/:kind/:id` | in Rust only |
| POST | `/api/site/:siteId/forum/categories/:categoryId/topics` | in Rust only |
| POST | `/api/site/:siteId/forum/topics/:topicId/posts` | in Rust only |
| POST | `/api/site/:siteId/forum/topics/:topicId/accept` | in Rust only |
| DELETE | `/api/site/:siteId/forum/posts/:postId` | in Rust only |
| GET | `/api/site/:siteId/pages/:pageId/comments` | in Rust only |
| POST | `/api/site/:siteId/pages/:pageId/comments` | in Rust only |
| POST | `/api/site/:siteId/report` | in Rust only |
| POST | `/api/site/:siteId/tickets` | in Rust only |
| POST | `/api/site/:siteId/tickets/:ticketId/messages` | in Rust only |
| POST | `/api/site/:siteId/applications/:candidatureId/messages` | in Rust only |

## `hono/routes/public/siteRender.ts`

2 routes, 17 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site/robots.txt` | in Rust only |
| GET | `/api/site/render/s/*` | acts on Discord |

## `hono/routes/public/stats.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/public/stats/icons/:guildId` | in Rust only |

## `hono/routes/shopAdmin.ts`

10 routes, 17 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/shop-admin/:guildId` | in Rust only |
| PUT | `/api/shop-admin/:guildId/settings` | in Rust only |
| POST | `/api/shop-admin/:guildId/offers` | in Rust only |
| POST | `/api/shop-admin/:guildId/offers/reorder` | in Rust only |
| PATCH | `/api/shop-admin/:guildId/offers/:offerId` | in Rust only |
| DELETE | `/api/shop-admin/:guildId/offers/:offerId` | in Rust only |
| POST | `/api/shop-admin/:guildId/codes` | in Rust only |
| PATCH | `/api/shop-admin/:guildId/codes/:codeId` | in Rust only |
| DELETE | `/api/shop-admin/:guildId/codes/:codeId` | in Rust only |
| POST | `/api/shop-admin/:guildId/orders/:orderId/decide` | in Rust only |

## `hono/routes/siteAdmin.ts`

46 routes, 29 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/site-editor/mine` | in Rust only |
| GET | `/api/site-admin/:guildId` | in Rust only |
| GET | `/api/site-admin/:guildId/pages/:pageId` | in Rust only |
| PATCH | `/api/site-admin/:guildId/pages/:pageId` | in Rust only |
| DELETE | `/api/site-admin/:guildId/pages/:pageId` | in Rust only |
| POST | `/api/site-admin/:guildId/pages/:pageId/publish` | acts on Discord |
| POST | `/api/site-admin/:guildId/pages/:pageId/unpublish` | in Rust only |
| POST | `/api/site-admin/:guildId/pages/:pageId/schedule` | in Rust only |
| POST | `/api/site-admin/:guildId/pages/:pageId/preview` | in Rust only |
| GET | `/api/site-admin/:guildId/pages/:pageId/revisions` | in Rust only |
| GET | `/api/site-admin/:guildId/pages/:pageId/revisions/:revisionId` | in Rust only |
| POST | `/api/site-admin/:guildId/pages/:pageId/revisions/:revisionId/restore` | in Rust only |
| GET | `/api/site-admin/:guildId/assets` | in Rust only |
| POST | `/api/site-admin/:guildId/assets` | in Rust |
| POST | `/api/site-admin/:guildId/visuals` | reads Discord |
| GET | `/api/site-admin/:guildId/stock` | in Rust only |
| POST | `/api/site-admin/:guildId/stock/import` | acts on Discord |
| GET | `/api/site-admin/:guildId/templates` | in Rust only |
| POST | `/api/site-admin/:guildId/templates` | reads Discord |
| POST | `/api/site-admin/:guildId/templates/undo` | in Rust only |
| POST | `/api/site-admin/:guildId/templates/keep` | in Rust only |
| POST | `/api/site-admin/:guildId/templates/:templateId/apply` | reads Discord |
| POST | `/api/site-admin/:guildId/templates/:templateId/report` | in Rust only |
| DELETE | `/api/site-admin/:guildId/templates/:templateId` | in Rust only |
| DELETE | `/api/site-admin/:guildId/assets/:assetId` | in Rust only |
| GET | `/api/site-admin/:guildId/comments` | in Rust only |
| PATCH | `/api/site-admin/:guildId/comments/:commentId` | reads Discord |
| DELETE | `/api/site-admin/:guildId/comments/:commentId` | in Rust only |
| GET | `/api/site-admin/:guildId/analytics` | in Rust only |
| GET | `/api/site-admin/:guildId/votes` | in Rust only |
| POST | `/api/site-admin/:guildId/votes` | in Rust only |
| POST | `/api/site-admin/:guildId/votes/reorder` | in Rust only |
| PATCH | `/api/site-admin/:guildId/votes/:voteSiteId` | in Rust only |
| POST | `/api/site-admin/:guildId/votes/:voteSiteId/secret` | in Rust only |
| DELETE | `/api/site-admin/:guildId/votes/:voteSiteId` | in Rust only |
| POST | `/api/site-admin/:guildId/auto/weekly` | acts on Discord |
| POST | `/api/site-admin/:guildId/auto/module-pages` | acts on Discord |
| GET | `/api/site-admin/:guildId/forum` | in Rust only |
| POST | `/api/site-admin/:guildId/forum/categories` | acts on Discord |
| POST | `/api/site-admin/:guildId/forum/categories/reorder` | in Rust only |
| PATCH | `/api/site-admin/:guildId/forum/categories/:categoryId` | acts on Discord |
| DELETE | `/api/site-admin/:guildId/forum/categories/:categoryId` | reads Discord |
| POST | `/api/site-admin/:guildId/forum/categories/:categoryId/import` | reads Discord |
| POST | `/api/site-admin/:guildId/forum/topics/:topicId/flags` | reads Discord |
| DELETE | `/api/site-admin/:guildId/forum/posts/:postId` | reads Discord |
| GET | `/api/site-admin/:guildId/staff-profile` | in Rust only |
| PUT | `/api/site-admin/:guildId/staff-profile` | in Rust only |

## `hono/routes/verification.ts`

5 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/verify/callback` | in Rust only |
| GET | `/api/verify/:guildId/:token` | in Rust only |
| POST | `/api/verify/:guildId/:token/captcha` | in Rust only |
| GET | `/api/verify/:guildId/:token/oauth` | in Rust only |
| POST | `/api/verify/:guildId/:token/complete` | in Rust only |

## `routes/admin.ts`

2 routes, 0 tables.

| | Route | Needs |
|---|---|---|
| ALL | `/api/admin` | other |
| ALL | `/api/admin/*` | other |

## `routes/dashboard/aiAssist.ts`

2 routes.

| | Route | Needs |
|---|---|---|
| GET | `…/ai/assist` | in Rust only |
| POST | `…/ai/assist` | in Rust only |

## `routes/dashboard/aiSettings.ts`

7 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/ai` | in Rust only |
| PUT | `…/ai/modules` | in Rust only |
| POST | `…/ai/keys` | in Rust only |
| PUT | `…/ai/keys/:keyId` | in Rust only |
| DELETE | `…/ai/keys/:keyId` | in Rust only |
| GET | `…/ai/keys/:keyId/models` | in Rust only |
| PUT | `…/ai/keys/:keyId/model` | in Rust only |

## `routes/dashboard/adminLock.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/admin-lock` | in Rust only |
| GET | `…/admin-lock/:requestId` | in Rust only |
| POST | `…/admin-lock/:requestId/decide` | in Rust only |

## `routes/dashboard/aegis.ts`

5 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/aegis` | bot memory |
| PATCH | `…/aegis` | in Rust only |
| POST | `…/aegis/test` | other |
| GET | `…/aegis/detections` | in Rust only |
| POST | `…/aegis/detections/:detectionId/:verdict{confirm/dismiss/unslow}` | in Rust only |

## `routes/dashboard/analytics.ts`

35 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/analytics/ask` | in Rust only |
| POST | `…/analytics/ai-report` | in Rust only |
| POST | `…/analytics/rescan-members` | reads Discord |
| ALL | `…/analytics/annotations` | in Rust only |
| DELETE | `…/analytics/annotations/:id` | in Rust only |
| ALL | `…/analytics/views` | in Rust only |
| DELETE | `…/analytics/views/:id` | in Rust only |
| ALL | `…/analytics/:kind{alerts/reports}` | in Rust only |
| ALL | `…/analytics/:kind{alerts/reports}/:id` | in Rust only |
| ALL | `…/analytics/:kind{alerts/reports}/:id/:tail` | in Rust only |
| GET | `…/analytics/activity/:view{hourly/rankings/breakdown}` | in Rust only |
| GET | `…/analytics/audience/:view{engagement/cohorts/funnel/lifecycle}` | in Rust only |
| GET | `…/analytics/conversation/:view{responses/concentration/channel-health/network}` | in Rust only |
| GET | `…/analytics/conversation/mentions` | in Rust only |
| GET | `…/analytics/commands/stats` | in Rust only |
| GET | `…/analytics/reaction-roles/stats` | in Rust only |
| GET | `…/analytics/climate` | in Rust only |
| GET | `…/analytics/server-tags` | in Rust only |
| GET | `…/analytics/boosts` | in Rust only |
| GET | `…/analytics/servers/:targetGuildId/insights` | in Rust only |
| GET | `…/analytics/servers/:targetGuildId` | in Rust only |
| GET | `…/analytics/members/overview` | in Rust only |
| GET | `…/analytics/insights/:view{growth/moderation/staff/words}` | in Rust only |
| GET | `…/analytics/:section{content/activity/channel-tree/filters}` | in Rust only |
| GET | `…/analytics/:section{categories}/:categoryId` | in Rust only |
| GET | `…/analytics/advanced` | in Rust only |
| GET | `…/analytics/channels/:channelId` | in Rust only |
| GET | `…/analytics/members` | in Rust only |
| GET | `…/analytics/correlation` | in Rust only |
| GET | `…/analytics/invites` | in Rust only |
| GET | `…/analytics/heatmap` | in Rust only |
| GET | `…/analytics/weekly-comparison` | in Rust only |
| GET | `…/analytics/growth-retention` | in Rust only |
| GET | `…/analytics/interactions` | in Rust only |
| GET | `…/analytics` | in Rust only |

## `routes/dashboard/archipelago.ts`

7 routes.

| | Route | Needs |
|---|---|---|
| GET | `…/archipelago` | in Rust only |
| PATCH | `…/archipelago/config` | in Rust only |
| GET | `…/archipelago/chart` | in Rust only |
| GET | `…/archipelago/chart.webp` | draws an image |
| POST | `…/archipelago/close` | draws an image |
| GET | `…/archipelago/purses/:userId` | in Rust only |
| POST | `…/archipelago/purses/:userId` | in Rust only |

## `routes/dashboard/auditEvents.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/audit-events` | in Rust only |
| GET | `…/audit-events/config` | in Rust only |
| PATCH | `…/audit-events/config` | in Rust only |
| GET | `…/audit-events/executors` | in Rust only |

## `routes/dashboard/automodSimulation.ts`

1 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/automod/simulate` | reads Discord |

## `routes/dashboard/backups.ts`

6 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/backups` | in Rust only |
| POST | `…/backups` | in Rust only |
| DELETE | `…/backups/:backupId` | in Rust only |
| POST | `…/backups/:backupId/restore` | in Rust only |
| GET | `…/backups/:backupId/export` | in Rust only |
| POST | `…/backups/import` | other |

## `routes/dashboard/banAppeals.ts`

10 routes, 21 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/appeals` | in Rust only |
| GET | `…/appeals/config` | in Rust only |
| PUT | `…/appeals/config` | in Rust only |
| GET | `…/appeals/blacklist` | in Rust only |
| DELETE | `…/appeals/blacklist/:userId` | in Rust only |
| GET | `…/appeals/moderator-stats` | in Rust only |
| POST | `…/appeals/:appealId/items/:itemId` | in Rust only |
| GET | `…/appeals/:appealId` | in Rust only |
| POST | `…/appeals/:appealId/decide` | in Rust only |
| POST | `…/appeals/:appealId/request-info` | in Rust only |

## `routes/dashboard/birthdays.ts`

6 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/birthdays` | in Rust only |
| PATCH | `…/birthdays/config` | in Rust only |
| POST | `…/birthdays/test` | in Rust only |
| GET | `…/birthdays/calendar.png` | reads Discord |
| POST | `…/birthdays/panel` | in Rust only |
| POST | `…/birthdays/role` | in Rust only |

## `routes/dashboard/campaigns.ts`

7 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/campaigns` | in Rust only |
| POST | `…/campaigns/audience-preview` | in Rust only |
| POST | `…/campaigns` | in Rust only |
| PATCH | `…/campaigns/:campaignId` | in Rust only |
| DELETE | `…/campaigns/:campaignId` | in Rust only |
| POST | `…/campaigns/:campaignId/status` | in Rust only |
| GET | `…/campaigns/:campaignId/report` | in Rust only |

## `routes/dashboard/channelHealth.ts`

6 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channel-health` | in Rust only |
| GET | `…/channel-health/analyse` | in Rust only |
| PUT | `…/channel-health/config` | in Rust only |
| POST | `…/channel-health/alerts/:alertId/resolve` | in Rust only |
| POST | `…/channel-health/split` | in Rust only |
| POST | `…/channel-health/archive` | in Rust only |

## `routes/dashboard/channelLinks.ts`

11 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channel-links` | in Rust only |
| GET | `…/channel-links/other-guilds` | in Rust only |
| POST | `…/channel-links/direct` | in Rust only |
| GET | `…/channel-links/invites` | in Rust only |
| POST | `…/channel-links/invites` | in Rust only |
| PATCH | `…/channel-links/:groupId` | in Rust only |
| DELETE | `…/channel-links/:groupId` | in Rust only |
| POST | `…/channel-links/:groupId/members` | in Rust only |
| PATCH | `…/channel-links/:groupId/members/:memberId` | in Rust only |
| DELETE | `…/channel-links/:groupId/members/:memberId` | in Rust only |
| POST | `…/channel-links/:groupId/invite` | in Rust only |

## `routes/dashboard/clans.ts`

15 routes, 19 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/clans` | in Rust only |
| PATCH | `…/clans` | in Rust only |
| POST | `…/clans` | in Rust only |
| PUT | `…/clans/:subAction` | in Rust only |
| DELETE | `…/clans/:subAction` | in Rust only |
| POST | `…/clans/distribute` | in Rust only |
| POST | `…/clans/clear` | in Rust only |
| POST | `…/clans/rebalance` | in Rust only |
| POST | `…/clans/rebalance/preview` | in Rust only |
| POST | `…/clans/reset-season` | acts on Discord |
| POST | `…/clans/reset-all` | in Rust only |
| POST | `…/clans/rollback-season` | in Rust only |
| GET | `…/clans/bets` | in Rust only |
| DELETE | `…/clans/bets/debts/:userId` | in Rust only |
| POST | `…/clans/points` | in Rust only |

## `routes/dashboard/customBot.ts`

9 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/custom-bot` | acts on Discord |
| PATCH | `…/custom-bot` | acts on Discord |
| POST | `…/custom-bot/branding` | in Rust only |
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
| GET | `…/custom-forms` | in Rust only |
| POST | `…/custom-forms` | in Rust only |
| POST | `…/custom-forms/:formId/duplicate` | in Rust only |
| GET | `…/custom-forms/:formId` | in Rust only |
| PATCH | `…/custom-forms/:formId` | in Rust only |
| DELETE | `…/custom-forms/:formId` | in Rust only |
| GET | `…/custom-forms/:formId/submissions` | in Rust only |

## `routes/dashboard/discordAutomod.ts`

1 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/automod/discord-events` | in Rust only |

## `routes/dashboard/doingLists.ts`

19 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| DELETE | `…/doing-lists/:listId/items/:itemId/links/:linkId` | in Rust only |
| GET | `…/doing-lists` | in Rust only |
| POST | `…/doing-lists` | in Rust only |
| GET | `…/doing-lists/assignees` | in Rust only |
| GET | `…/doing-lists/search` | in Rust only |
| GET | `…/doing-lists/for/:source` | in Rust only |
| GET | `…/doing-lists/:listId` | in Rust only |
| PATCH | `…/doing-lists/:listId` | in Rust only |
| DELETE | `…/doing-lists/:listId` | in Rust only |
| PUT | `…/doing-lists/:listId/columns/order` | in Rust only |
| POST | `…/doing-lists/:listId/columns` | in Rust only |
| PATCH | `…/doing-lists/:listId/columns/:columnId` | in Rust only |
| DELETE | `…/doing-lists/:listId/columns/:columnId` | in Rust only |
| POST | `…/doing-lists/:listId/items` | in Rust only |
| GET | `…/doing-lists/:listId/items/:itemId/events` | in Rust only |
| POST | `…/doing-lists/:listId/items/:itemId/comments` | in Rust only |
| POST | `…/doing-lists/:listId/items/:itemId/links` | in Rust only |
| PATCH | `…/doing-lists/:listId/items/:itemId` | in Rust only |
| DELETE | `…/doing-lists/:listId/items/:itemId` | in Rust only |

## `routes/dashboard/drops.ts`

5 routes, 12 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/drops` | in Rust only |
| GET | `…/drops/history` | in Rust only |
| GET | `…/drops/history/:dropId` | in Rust only |
| PUT | `…/drops` | in Rust only |
| PUT | `…/drops/:subAction` | in Rust only |

## `routes/dashboard/economy.ts`

62 routes, 35 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/economy/rpg-channels` | in Rust only |
| PUT | `…/economy/rpg-channels` | in Rust only |
| GET | `…/economy/gambling` | in Rust only |
| PUT | `…/economy/gambling` | in Rust only |
| GET | `…/economy/config` | in Rust only |
| PATCH | `…/economy/config` | in Rust only |
| GET | `…/economy/items` | in Rust only |
| POST | `…/economy/items` | in Rust only |
| POST | `…/economy/items/difficulty` | in Rust only |
| DELETE | `…/economy/items/:itemId` | in Rust only |
| GET | `…/economy/monsters` | in Rust only |
| POST | `…/economy/monsters` | in Rust only |
| POST | `…/economy/monsters/difficulty` | in Rust only |
| GET | `…/economy/monsters/export` | in Rust only |
| POST | `…/economy/monsters/import` | in Rust only |
| PATCH | `…/economy/monsters/:monsterId` | in Rust only |
| DELETE | `…/economy/monsters/:monsterId` | in Rust only |
| GET | `…/economy/quests` | in Rust only |
| POST | `…/economy/quests` | in Rust only |
| DELETE | `…/economy/quests/:questId` | in Rust only |
| GET | `…/economy/fish` | in Rust only |
| POST | `…/economy/fish` | in Rust only |
| GET | `…/economy/dungeons` | in Rust only |
| POST | `…/economy/dungeons` | in Rust only |
| DELETE | `…/economy/dungeons/:id/first-clear` | in Rust only |
| GET | `…/economy/tower` | in Rust only |
| POST | `…/economy/tower` | in Rust only |
| POST | `…/economy/tower/layout` | in Rust only |
| GET | `…/economy/tower/clan` | in Rust only |
| POST | `…/economy/tower/clan` | in Rust only |
| POST | `…/economy/tower/clan/layout` | in Rust only |
| POST | `…/economy/tower/preview` | draws an image |
| POST | `…/economy/tower/simulate` | in Rust only |
| POST | `…/economy/tower/reset` | in Rust only |
| POST | `…/economy/tower/season` | in Rust only |
| POST | `…/economy/tower/rewards` | in Rust only |
| DELETE | `…/economy/tower/rewards/:id` | in Rust only |
| GET | `…/economy/titles` | in Rust only |
| POST | `…/economy/titles` | in Rust only |
| DELETE | `…/economy/titles/:titleId` | in Rust only |
| GET | `…/economy/recipes` | in Rust only |
| POST | `…/economy/recipes` | in Rust only |
| DELETE | `…/economy/recipes/:recipeId` | in Rust only |
| GET | `…/economy/raid` | in Rust only |
| POST | `…/economy/raid/bosses` | in Rust only |
| POST | `…/economy/raid/seed` | in Rust only |
| POST | `…/economy/raid/start` | in Rust only |
| DELETE | `…/economy/raid/bosses/:bossId` | in Rust only |
| GET | `…/economy/players` | in Rust only |
| GET | `…/economy/players/:userId/inventory` | in Rust only |
| POST | `…/economy/players/:userId/inventory` | in Rust only |
| DELETE | `…/economy/players/:userId/inventory/:itemId` | in Rust only |
| PATCH | `…/economy/players/:userId` | in Rust only |
| GET | `…/economy/events` | in Rust only |
| POST | `…/economy/events` | in Rust only |
| PATCH | `…/economy/events/:eventId` | in Rust only |
| DELETE | `…/economy/events/:eventId` | in Rust only |
| GET | `…/economy/guilds` | in Rust only |
| PATCH | `…/economy/guilds/:rpgGuildId` | in Rust only |
| DELETE | `…/economy/guilds/:rpgGuildId/members/:userId` | in Rust only |
| DELETE | `…/economy/guilds/:rpgGuildId` | in Rust only |
| POST | `…/economy/reset` | in Rust only |

## `routes/dashboard/evaluations.ts`

3 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/evaluations` | in Rust only |
| POST | `…/evaluations/generate` | in Rust only |
| PATCH | `…/evaluations/:evaluationId` | in Rust only |

## `routes/dashboard/events.ts`

18 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/events/:eventId/tournament` | in Rust only |
| POST | `…/events/:eventId/tournament/generate` | in Rust only |
| POST | `…/events/:eventId/tournament/reset` | in Rust only |
| POST | `…/events/:eventId/tournament/swap` | in Rust only |
| PUT | `…/events/:eventId/tournament/matches/:stage/:round/:position` | in Rust only |
| DELETE | `…/events/:eventId/tournament/matches/:stage/:round/:position` | in Rust only |
| GET | `…/events` | in Rust only |
| POST | `…/events` | in Rust only |
| GET | `…/events/:eventId` | in Rust only |
| DELETE | `…/events/:eventId` | in Rust only |
| POST | `…/events/:eventId/publish` | in Rust only |
| POST | `…/events/:eventId/next` | in Rust only |
| POST | `…/events/:eventId/prev` | in Rust only |
| POST | `…/events/:eventId/finish` | in Rust only |
| PATCH | `…/events/:eventId` | in Rust only |
| GET | `…/events/:eventId/stats` | in Rust only |
| GET | `…/events/:eventId/registrations` | in Rust only |
| DELETE | `…/events/:eventId/registrations/:userId` | in Rust only |

## `routes/dashboard/general.ts`

17 routes, 29 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/dashboard/translate` | acts on Discord |
| GET | `/api/dashboard/guilds` | reads Discord |
| GET | `/api/dashboard/presets/shared/:shareToken` | in Rust only |
| POST | `…/onboarding/complete` | in Rust only |
| GET | `…/onboarding/state` | in Rust only |
| PUT | `…/onboarding/state` | in Rust only |
| GET | `…/channels` | in Rust only |
| POST | `…/activate` | acts on Discord |
| GET | `…/user-settings` | in Rust only |
| PUT | `…/user-settings` | in Rust only |
| GET | `…/layout-presets` | in Rust only |
| POST | `…/layout-presets` | in Rust only |
| POST | `…/layout-presets/import` | in Rust only |
| DELETE | `…/layout-presets/:presetId` | in Rust only |
| POST | `…/layout-presets/:presetId/share` | in Rust only |
| POST | `…/layout-presets/:presetId/apply` | in Rust only |
| GET | `…/exports/progression` | in Rust only |

## `routes/dashboard/generalistModules.ts`

75 routes, 30 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/leveling/role-resync` | in Rust only |
| POST | `…/leveling/role-resync` | in Rust only |
| GET | `…/leveling` | in Rust only |
| GET | `…/leveling/leaderboard` | in Rust only |
| GET | `…/leveling/curve-impact` | in Rust only |
| POST | `…/leveling/level-up-channel` | in Rust only |
| PATCH | `…/leveling` | in Rust only |
| POST | `…/leveling/rewards` | in Rust only |
| DELETE | `…/leveling/rewards/:rewardId` | in Rust only |
| POST | `…/leveling/import/extract` | other |
| POST | `…/leveling/import` | in Rust only |
| GET | `…/leveling/boosts` | in Rust only |
| POST | `…/leveling/boosts` | in Rust only |
| DELETE | `…/leveling/boosts/:boostId` | in Rust only |
| GET | `…/giveaways/config` | in Rust only |
| PUT | `…/giveaways/config` | in Rust only |
| GET | `…/giveaways/config/presets` | in Rust only |
| POST | `…/giveaways/config/presets` | in Rust only |
| PUT | `…/giveaways/config/presets/:presetId` | in Rust only |
| DELETE | `…/giveaways/config/presets/:presetId` | in Rust only |
| GET | `…/giveaways/items` | in Rust only |
| GET | `…/giveaways/templates` | in Rust only |
| POST | `…/giveaways/templates` | in Rust only |
| PUT | `…/giveaways/templates/:templateId` | in Rust only |
| DELETE | `…/giveaways/templates/:templateId` | in Rust only |
| GET | `…/giveaways` | in Rust only |
| POST | `…/giveaways` | in Rust only |
| POST | `…/giveaways/:giveawayId/end` | in Rust only |
| POST | `…/giveaways/:giveawayId/reroll` | in Rust only |
| DELETE | `…/giveaways/:giveawayId` | in Rust only |
| GET | `…/giveaways/:giveawayId/participants` | in Rust only |
| DELETE | `…/giveaways/:giveawayId/participants/:userId` | in Rust only |
| PUT | `…/giveaways/blocked/:userId` | in Rust only |
| DELETE | `…/giveaways/blocked/:userId` | in Rust only |
| POST | `…/announcement/autorole-rescan` | reads Discord |
| GET | `…/announcement` | in Rust only |
| PATCH | `…/announcement` | in Rust only |
| GET | `…/welcome-thread` | in Rust only |
| PATCH | `…/welcome-thread` | in Rust only |
| PUT | `…/welcome-thread/steps` | in Rust only |
| PUT | `…/welcome-thread/pages` | in Rust only |
| GET | `…/reaction-roles` | in Rust only |
| POST | `…/reaction-roles` | in Rust only |
| GET | `…/reaction-roles/presets/:key` | in Rust only |
| POST | `…/reaction-roles/:menuId/republish` | in Rust only |
| PATCH | `…/reaction-roles/:menuId` | in Rust only |
| DELETE | `…/reaction-roles/:menuId` | in Rust only |
| GET | `…/triggers` | in Rust only |
| POST | `…/triggers` | in Rust only |
| PATCH | `…/triggers/:id` | in Rust only |
| DELETE | `…/triggers/:id` | in Rust only |
| GET | `…/triggers/emojis` | in Rust only |
| GET | `…/automod` | in Rust only |
| PATCH | `…/automod` | in Rust only |
| POST | `…/embed-builder` | in Rust only |
| GET | `…/confessions` | in Rust only |
| PATCH | `…/confessions/config` | in Rust only |
| POST | `…/confessions/panel` | in Rust only |
| GET | `…/daily-questions` | in Rust only |
| POST | `…/daily-questions` | in Rust only |
| PATCH | `…/daily-questions/:seriesId` | in Rust only |
| DELETE | `…/daily-questions/:seriesId` | in Rust only |
| POST | `…/daily-questions/:seriesId/questions` | in Rust only |
| POST | `…/daily-questions/items/:questionId/approve` | in Rust only |
| DELETE | `…/daily-questions/items/:questionId` | in Rust only |
| GET | `…/fun` | in Rust only |
| PATCH | `…/fun` | in Rust only |
| POST | `…/fun/counting/reset` | in Rust only |
| POST | `…/fun/guess-number/reset` | in Rust only |
| POST | `…/fun/word-chain/reset` | in Rust only |
| POST | `…/fun/emoji-riddle/reset` | in Rust only |
| GET | `…/fun/emoji-riddles` | in Rust only |
| POST | `…/fun/emoji-riddles` | in Rust only |
| PATCH | `…/fun/emoji-riddles/:riddleId` | in Rust only |
| DELETE | `…/fun/emoji-riddles/:riddleId` | in Rust only |

## `routes/dashboard/ghostMembers.ts`

7 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/ghost-members` | in Rust only |
| GET | `…/ghost-members/members` | in Rust only |
| PATCH | `…/ghost-members/config` | in Rust only |
| POST | `…/ghost-members/recompute` | in Rust only |
| POST | `…/ghost-members/prune/preview` | in Rust only |
| POST | `…/ghost-members/prune` | in Rust only |
| GET | `…/ghost-members/runs` | in Rust only |

## `routes/dashboard/homeTasks.ts`

1 routes, 24 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/home-tasks` | in Rust only |

## `routes/dashboard/homeWidgets.ts`

1 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/home-widgets` | in Rust (its `hosting` section is asked from the bot: it is the state of its process) |

## `routes/dashboard/leadership.ts`

3 routes, 15 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/dashboard/users/:userId/profile` | in Rust only |
| GET | `/api/dashboard/users/:userId/staff-stats` | in Rust only |
| GET | `…/leadership` | in Rust only |

## `routes/dashboard/leadership/absences.ts`

13 routes, 25 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/absences` | in Rust only |
| GET | `…/absences/calendar-data` | in Rust only |
| GET | `…/absences/planning-extras` | in Rust only |
| GET | `…/absences/ical-link` | in Rust only |
| POST | `…/absences/ical-link/regenerate` | in Rust only |
| GET | `…/absences/superiors` | in Rust only |
| GET | `…/absences/config` | in Rust only |
| POST | `…/absences/config` | in Rust only |
| PUT | `…/absences/approval` | in Rust only |
| POST | `…/absences` | in Rust only |
| PATCH | `…/absences/:absenceId` | in Rust only |
| DELETE | `…/absences/:absenceId` | in Rust only |
| GET | `…/absences/export` | in Rust only |

## `routes/dashboard/leadership/apiKeys.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/api-keys` | in Rust only |
| GET | `…/api-keys` | in Rust only |
| DELETE | `…/api-keys/:keyId` | in Rust only |

## `routes/dashboard/leadership/calls.ts`

6 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/calls` | in Rust only |
| POST | `…/calls` | in Rust only |
| PATCH | `…/calls/:callId` | in Rust only |
| DELETE | `…/calls/:callId` | in Rust only |
| GET | `…/calls/config` | in Rust only |
| POST | `…/calls/config` | in Rust only |

## `routes/dashboard/leadership/meetings.ts`

5 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/meetings/:meetingId/rsvp` | in Rust only |
| GET | `…/meetings` | in Rust only |
| POST | `…/meetings` | in Rust only |
| PATCH | `…/meetings/:meetingId` | in Rust only |
| DELETE | `…/meetings/:meetingId` | in Rust only |

## `routes/dashboard/leadership/memberCaseLayouts.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/member-case-layout` | in Rust only |
| PUT | `…/member-case-layout` | in Rust only |

## `routes/dashboard/leadership/mentorReports.ts`

1 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/mentor-reports` | in Rust only |

## `routes/dashboard/leadership/reminders.ts`

3 routes, 0 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/reminders` | in Rust only |
| POST | `…/reminders` | in Rust only |
| DELETE | `…/reminders/:reminderId` | in Rust only |

## `routes/dashboard/leadership/staff.ts`

51 routes, 22 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/staff/list-panels` | in Rust only |
| POST | `…/staff/list-panels` | in Rust only |
| PATCH | `…/staff/list-panels/:panelId` | in Rust only |
| DELETE | `…/staff/list-panels/:panelId` | in Rust only |
| GET | `…/staff/alerts` | in Rust only |
| GET | `…/staff/discord-members` | in Rust only |
| GET | `…/staff/members` | in Rust only |
| POST | `…/staff/members` | in Rust only |
| GET | `…/staff/members/:userId` | in Rust only |
| GET | `…/staff/members/:userId/scorecard` | in Rust only |
| PATCH | `…/staff/members/:userId` | in Rust only |
| POST | `…/staff/members/:userId/tutor` | in Rust only |
| GET | `…/staff/:staffUserId{[0-9]+}/notes` | in Rust only |
| POST | `…/staff/:staffUserId{[0-9]+}/notes` | in Rust only |
| DELETE | `…/staff/:staffUserId{[0-9]+}/notes/:noteId` | in Rust only |
| GET | `…/staff/warnings` | in Rust only |
| POST | `…/staff/warnings` | in Rust only |
| DELETE | `…/staff/warnings/:warningId` | in Rust only |
| POST | `…/staff/blacklist` | in Rust only |
| DELETE | `…/staff/blacklist/:userId` | in Rust only |
| GET | `…/staff/roles` | in Rust only |
| POST | `…/staff/roles` | in Rust only |
| PATCH | `…/staff/roles/order` | in Rust only |
| PATCH | `…/staff/roles/:roleId` | in Rust only |
| DELETE | `…/staff/roles/:roleId` | in Rust only |
| GET | `…/staff/config` | in Rust only |
| PATCH | `…/staff/config` | in Rust only |
| GET | `…/staff/hierarchies` | in Rust only |
| POST | `…/staff/hierarchies` | in Rust only |
| POST | `…/staff/hierarchies/separators/apply` | in Rust only |
| GET | `…/staff/hierarchies/schema` | in Rust only |
| GET | `…/staff/org-canvas` | in Rust only |
| PUT | `…/staff/org-canvas` | in Rust only |
| PATCH | `…/staff/hierarchies/:id` | in Rust only |
| DELETE | `…/staff/hierarchies/:id` | in Rust only |
| POST | `…/staff/hierarchies/:id/import-roles` | in Rust only |
| POST | `…/staff/members/:userId/hierarchy-grade` | in Rust only |
| DELETE | `…/staff/members/:userId/hierarchy-grade/:hierarchyId` | in Rust only |
| GET | `…/staff/polls` | in Rust only |
| POST | `…/staff/polls` | in Rust only |
| POST | `…/staff/polls/vote` | in Rust only |
| PATCH | `…/staff/polls/:pollId/close` | in Rust only |
| GET | `…/staff/resignations` | in Rust only |
| POST | `…/staff/resignations` | in Rust only |
| PATCH | `…/staff/resignations/:resignationId` | in Rust only |
| POST | `…/staff/resignations/:resignationId/ticket` | in Rust only |
| GET | `…/staff/clearance-levels` | in Rust only |
| POST | `…/staff/clearance-levels` | in Rust only |
| PATCH | `…/staff/clearance-levels/:levelId` | in Rust only |
| DELETE | `…/staff/clearance-levels/:levelId` | in Rust only |
| PATCH | `…/staff/:staffUserId{[0-9]+}/clearances` | in Rust only |

## `routes/dashboard/leadership/tasks.ts`

4 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tasks` | in Rust only |
| POST | `…/tasks` | in Rust only |
| PATCH | `…/tasks/:taskId` | in Rust only |
| DELETE | `…/tasks/:taskId` | in Rust only |

## `routes/dashboard/leadership/testingPeriods.ts`

3 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/testing-periods` | in Rust only |
| POST | `…/testing-periods` | in Rust only |
| PATCH | `…/testing-periods/:periodId` | in Rust only |

## `routes/dashboard/leadership/tutoring.ts`

19 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tutoring/overview` | in Rust only |
| GET | `…/tutoring/candidates` | in Rust only |
| GET | `…/tutoring/config` | in Rust only |
| PATCH | `…/tutoring/config` | in Rust only |
| GET | `…/tutoring/items` | in Rust only |
| POST | `…/tutoring/items` | in Rust only |
| DELETE | `…/tutoring/items/:itemId` | in Rust only |
| GET | `…/tutoring/apprentice-progress` | in Rust only |
| GET | `…/tutoring/tutor-dashboard` | in Rust only |
| POST | `…/tutoring/periods` | in Rust only |
| GET | `…/tutoring/periods/:periodId` | in Rust only |
| PATCH | `…/tutoring/periods/:periodId` | in Rust only |
| DELETE | `…/tutoring/periods/:periodId` | in Rust only |
| POST | `…/tutoring/periods/:periodId/missions-board` | in Rust only |
| PUT | `…/tutoring/periods/:periodId/objectives/:itemId` | in Rust only |
| POST | `…/tutoring/periods/:periodId/reports` | in Rust only |
| POST | `…/tutoring/periods/:periodId/logs` | in Rust only |
| DELETE | `…/tutoring/periods/:periodId/grants` | in Rust only |
| POST | `…/tutoring/periods/:periodId/decision` | in Rust only |

## `routes/dashboard/leadership/wellbeing.ts`

11 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/status` | in Rust only |
| GET | `…/wellbeing/config` | in Rust only |
| PUT | `…/wellbeing/config` | in Rust only |
| POST | `…/wellbeing/access-review` | in Rust only |
| PUT | `…/wellbeing/board-columns` | in Rust only |
| PUT | `…/wellbeing/customization` | in Rust only |
| GET | `…/wellbeing/customization/sources` | in Rust only |
| POST | `…/wellbeing/customization/import` | in Rust only |
| GET | `…/wellbeing/alert-preview` | in Rust only |
| POST | `…/wellbeing/dissolution/cancel` | in Rust only |
| GET | `…/wellbeing/journal` | in Rust only |

## `routes/dashboard/leadership/wellbeingBreakGlass.ts`

4 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/break-glass` | in Rust only |
| POST | `…/wellbeing/break-glass/:logId/decide` | in Rust only |
| POST | `…/wellbeing/break-glass/:logId/end` | in Rust only |
| GET | `…/wellbeing/break-glass-logs` | in Rust only |

## `routes/dashboard/leadership/wellbeingCare.ts`

8 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/cases/:caseId/reporter-reply` | in Rust only |
| GET | `…/wellbeing/resources` | in Rust only |
| PUT | `…/wellbeing/resources` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/send-resources` | in Rust only |
| GET | `…/wellbeing/signals` | in Rust only |
| POST | `…/wellbeing/signals/:signalId/dismiss` | in Rust only |
| GET | `…/wellbeing/report-panel/templates` | in Rust only |
| POST | `…/wellbeing/report-panel` | in Rust only |

## `routes/dashboard/leadership/wellbeingCaseItems.ts`

8 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/wellbeing/cases/:caseId/notes` | in Rust only |
| PATCH | `…/wellbeing/cases/:caseId/notes/:noteId` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/attachments` | in Rust only |
| DELETE | `…/wellbeing/cases/:caseId/attachments/:attachmentId` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/tasks` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/plan` | in Rust only |
| PATCH | `…/wellbeing/cases/:caseId/tasks/:taskId` | in Rust only |
| DELETE | `…/wellbeing/cases/:caseId/tasks/:taskId` | in Rust only |

## `routes/dashboard/leadership/wellbeingCases.ts`

11 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/cases` | in Rust only |
| GET | `…/wellbeing/cases/:caseId` | in Rust only |
| POST | `…/wellbeing/cases` | in Rust only |
| POST | `…/wellbeing/cases/from-ticket` | in Rust only |
| PATCH | `…/wellbeing/cases/:caseId` | in Rust only |
| DELETE | `…/wellbeing/cases/:caseId` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/restore` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/extend` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/export` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/purge-request` | in Rust only |
| POST | `…/wellbeing/cases/:caseId/purge` | in Rust only |

## `routes/dashboard/leadership/wellbeingNetwork.ts`

5 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/network/pool` | in Rust only |
| PUT | `…/wellbeing/cases/:caseId/network-referent` | in Rust only |
| GET | `…/wellbeing/network/cases` | in Rust only |
| GET | `…/wellbeing/network/cases/:caseId` | in Rust only |
| POST | `…/wellbeing/network/cases/:caseId/notes` | in Rust only |

## `routes/dashboard/leadership/wellbeingProfiles.ts`

6 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/profiles` | in Rust only |
| GET | `…/wellbeing/profiles/:subjectUserId` | in Rust only |
| PUT | `…/wellbeing/profiles/:subjectUserId/tags` | in Rust only |
| POST | `…/wellbeing/profiles/:subjectUserId/notes` | in Rust only |
| POST | `…/wellbeing/profiles/:subjectUserId/notes/:noteId/extend` | in Rust only |
| DELETE | `…/wellbeing/profiles/:subjectUserId/notes/:noteId` | in Rust only |

## `routes/dashboard/leadership/wellbeingWorkload.ts`

4 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/wellbeing/agenda` | in Rust only |
| GET | `…/wellbeing/stats` | in Rust only |
| GET | `…/wellbeing/team` | in Rust only |
| GET | `…/wellbeing/assignee-suggestion` | in Rust only |

## `routes/dashboard/lotteries.ts`

14 routes, 13 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/lotteries` | in Rust only |
| GET | `…/lotteries/overview` | in Rust only |
| GET | `…/lotteries/:lotteryId/stats` | in Rust only |
| GET | `…/lotteries/:lotteryId/members/:userId` | in Rust only |
| POST | `…/lotteries` | in Rust only |
| PUT | `…/lotteries/:lotteryId` | in Rust only |
| DELETE | `…/lotteries/:lotteryId` | in Rust only |
| POST | `…/lotteries/:lotteryId/publish` | in Rust only |
| POST | `…/lotteries/:lotteryId/draw` | in Rust only |
| POST | `…/lotteries/:lotteryId/cancel` | in Rust only |
| POST | `…/lotteries/:lotteryId/retry-prizes` | in Rust only |
| POST | `…/lotteries/:lotteryId/requests/:requestId/${decision}` | in Rust only |
| POST | `…/lotteries/:lotteryId/winners/:winnerId/delivered` | in Rust only |
| POST | `…/lotteries/:lotteryId/winners/:winnerId/reroll` | in Rust only |

## `routes/dashboard/marketplace.ts`

7 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/marketplace` | in Rust only |
| GET | `…/marketplace/listings` | in Rust only |
| POST | `…/marketplace/listings/:listingId/withdraw` | in Rust only |
| GET | `…/marketplace/history` | in Rust only |
| GET | `…/marketplace/stats` | in Rust only |
| GET | `…/marketplace/settings` | in Rust only |
| PATCH | `…/marketplace/settings` | in Rust only |

## `routes/dashboard/mcp.ts`

5 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/mcp-logs` | bot memory |
| GET | `…/mcp-keys` | in Rust only |
| POST | `…/mcp-keys` | in Rust only |
| GET | `…/mcp-keys/:keyId/direct-url` | in Rust only |
| DELETE | `…/mcp-keys/:keyId` | in Rust only |

## `routes/dashboard/memberProfile.ts`

2 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/members/:userId/summary` | in Rust only |
| GET | `…/members/:userId/timeline` | in Rust only |

## `routes/dashboard/members.ts`

20 routes, 26 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/linked-accounts` | in Rust only |
| PATCH | `…/linked-accounts/:id` | in Rust only |
| DELETE | `…/linked-accounts/:id` | in Rust only |
| GET | `…/detections` | in Rust only |
| GET | `…/detections/:userId` | in Rust only |
| POST | `…/detections/:userId/link` | in Rust only |
| POST | `…/detections/:userId/dismiss` | in Rust only |
| POST | `…/detections/:userId/restore` | in Rust only |
| POST | `…/detections/scan` | in Rust only |
| GET | `…/members/identities` | in Rust only |
| GET | `…/members/search` | in Rust only |
| GET | `…/members/:userId` | in Rust only |
| POST | `…/members/:userId/link` | in Rust only |
| DELETE | `…/members/:userId/link/:targetId` | in Rust only |
| POST | `…/members/:userId/actions` | in Rust only |
| PATCH | `…/members/:userId/note` | in Rust only |
| GET | `…/invitations` | in Rust only |
| POST | `…/invitations/suspended-inviters` | in Rust only |
| DELETE | `…/invitations/suspended-inviters/:userId` | in Rust only |
| POST | `…/invitations/inviters/:userId/purge` | in Rust only |

## `routes/dashboard/messageLogs.ts`

6 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/message-logs/search` | in Rust only |
| GET | `…/message-logs/channels` | in Rust only |
| GET | `…/message-logs/stats` | in Rust only |
| PATCH | `…/message-logs/config` | in Rust only |
| DELETE | `…/message-logs` | in Rust only |
| DELETE | `…/message-logs/:id` | in Rust only |

## `routes/dashboard/migration.ts`

4 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/migration` | in Rust only |
| POST | `…/migration/apply` | in Rust only |
| POST | `…/migration/inspect` | in Rust only |
| POST | `…/migration/assign` | in Rust only |

## `routes/dashboard/modules/auto-thread-panels.ts`

5 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/auto-thread/panels` | in Rust only |
| POST | `…/auto-thread/panels` | in Rust only |
| PUT | `…/auto-thread/panels/:id` | in Rust only |
| POST | `…/auto-thread/panels/:id/publish` | in Rust only |
| DELETE | `…/auto-thread/panels/:id` | in Rust only |

## `routes/dashboard/modules/auto-thread.ts`

8 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/auto-thread/configs` | in Rust only |
| POST | `…/auto-thread/configs` | in Rust only |
| POST | `…/auto-thread/configs/reorder` | in Rust only |
| PUT | `…/auto-thread/configs/:id` | in Rust only |
| POST | `…/auto-thread/configs/:id/duplicate` | in Rust only |
| DELETE | `…/auto-thread/configs/:id` | in Rust only |
| GET | `…/auto-thread` | in Rust only |
| PATCH | `…/auto-thread` | in Rust only |

## `routes/dashboard/modules/banned-words.ts`

4 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/banned-words` | in Rust only |
| POST | `…/banned-words` | in Rust only |
| PATCH | `…/banned-words/:wordId` | in Rust only |
| DELETE | `…/banned-words/:wordId` | in Rust only |

## `routes/dashboard/modules/channels-management.ts`

13 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/channels-management/by-channel` | in Rust only |
| PATCH | `…/channels-management/by-channel/:channelId` | in Rust only |
| PATCH | `…/channels-management/channel/:channelId` | in Rust only |
| DELETE | `…/channels-management/channel/:channelId` | in Rust only |
| POST | `…/channels-management/rescan-stats` | reads Discord |
| GET | `…/channels-management/sticky` | in Rust only |
| POST | `…/channels-management/sticky` | in Rust only |
| DELETE | `…/channels-management/sticky/:channelId` | in Rust only |
| POST | `…/channels-management/sticky/:channelId/repost` | in Rust only |
| GET | `…/channels-management/temp-voice/channels` | in Rust only |
| PATCH | `…/channels-management/temp-voice/channels/:channelId` | acts on Discord |
| GET | `…/channels-management` | in Rust only |
| PATCH | `…/channels-management` | acts on Discord |

## `routes/dashboard/modules/command-access.ts`

1 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/command-access` | in Rust only |

## `routes/dashboard/modules/emoji-bans.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/emoji-bans` | in Rust only |
| POST | `…/emoji-bans` | in Rust only |
| DELETE | `…/emoji-bans/:id` | in Rust only |
| GET | `…/emoji-bans/search` | in Rust only |
| GET | `…/emoji-bans/sources/:sourceId` | in Rust only |

## `routes/dashboard/modules/import.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/import` | in Rust only |

## `routes/dashboard/modules/logs.ts`

3 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/logs/event-configs` | in Rust only |
| PUT | `…/logs/event-configs` | in Rust only |
| POST | `…/logs/event-configs/:eventType/test` | in Rust only |

## `routes/dashboard/modules/management.ts`

2 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/management/features/:featureKey/role-access` | in Rust only |
| PUT | `…/management/features/:featureKey/key-access` | in Rust only |

## `routes/dashboard/modules/modules.ts`

2 routes, 13 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/modules/stats` | in Rust only |
| PUT | `…/modules/:moduleId` | in Rust only |

## `routes/dashboard/modules/news.ts`

7 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/news` | in Rust only |
| POST | `…/news` | in Rust only |
| PATCH | `…/news/:articleId` | in Rust only |
| DELETE | `…/news/:articleId` | in Rust only |
| GET | `…/news/category-configs` | in Rust only |
| POST | `…/news/category-configs` | in Rust only |
| DELETE | `…/news/category-configs/:id` | in Rust only |

## `routes/dashboard/modules/nickname-moderation.ts`

2 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/nickname-moderation` | in Rust only |
| PATCH | `…/nickname-moderation` | in Rust only |

## `routes/dashboard/modules/notifications.ts`

3 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/notifications/features` | in Rust only |
| PATCH | `…/notifications/features/:featureKey` | in Rust only |
| PUT | `…/notifications` | in Rust only |

## `routes/dashboard/modules/presets.ts`

1 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/presets` | in Rust only |

## `routes/dashboard/modules/regulation.ts`

5 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/regulation/articles` | in Rust only |
| PATCH | `…/regulation/articles/reorder` | in Rust only |
| PATCH | `…/regulation/articles/:articleId` | in Rust only |
| DELETE | `…/regulation/articles/:articleId` | in Rust only |
| POST | `…/regulation/publish` | in Rust only |

## `routes/dashboard/modules/sanctions.ts`

13 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/sanctions/tables` | in Rust only |
| POST | `…/sanctions/bulk` | in Rust only |
| DELETE | `…/sanctions/:sanctionId` | in Rust only |
| GET | `…/sanctions/deleted` | in Rust only |
| POST | `…/sanctions/deleted/:deletionId/restore` | in Rust only |
| POST | `…/sanctions/import` | in Rust only |
| POST | `…/sanctions/evidence-files` | in Rust only |
| GET | `…/sanctions/evidence-files/:reportId/signed-url` | in Rust only |
| DELETE | `…/sanctions/evidence-files/:reportId` | in Rust only |
| POST | `…/sanctions/reports` | in Rust only |
| PATCH | `…/sanctions/reports/:reportId` | in Rust only |
| GET | `…/sanctions/reports/discord-messages` | in Rust only |
| POST | `…/sanctions/reports/discord-transcripts` | in Rust only |

## `routes/dashboard/modules/server-template.ts`

4 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/server-template` | in Rust only |
| POST | `…/server-template/apply` | in Rust only |
| POST | `…/server-template/channel` | in Rust only |
| POST | `…/server-template/roles` | in Rust only |

## `routes/dashboard/modules/social-follows.ts`

9 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/social-follows` | in Rust only |
| POST | `…/social-follows/youtube` | other |
| DELETE | `…/social-follows/youtube/:followId` | in Rust only |
| POST | `…/social-follows/twitch` | other |
| DELETE | `…/social-follows/twitch/:followId` | in Rust only |
| POST | `…/social-follows/github` | other |
| DELETE | `…/social-follows/github/:followId` | in Rust only |
| POST | `…/social-follows/huggingface` | in Rust only |
| DELETE | `…/social-follows/huggingface/:followId` | in Rust only |

## `routes/dashboard/modules/starboard.ts`

4 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/starboard` | in Rust only |
| GET | `…/starboard/entries` | in Rust only |
| PATCH | `…/starboard` | in Rust only |
| POST | `…/starboard/entries/:entryId/:action` | in Rust only |

## `routes/dashboard/modules/tag-automod.ts`

7 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tag-automod` | in Rust only |
| PATCH | `…/tag-automod` | in Rust only |
| GET | `…/tag-automod/search` | in Rust only |
| POST | `…/tag-automod/rules` | in Rust only |
| GET | `…/tag-automod/events` | in Rust only |
| POST | `…/tag-automod/rescan` | in Rust only |
| POST | `…/tag-automod/scan` | in Rust only |

## `routes/dashboard/modules/template.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| PUT | `…/template` | in Rust only |

## `routes/dashboard/modules/ticketHelpdesk.ts`

5 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tickets/stats` | in Rust only |
| GET | `…/tickets/agents` | in Rust only |
| PATCH | `…/tickets/:ticketId/properties` | in Rust only |
| POST | `…/tickets/:ticketId/:decision{approve/reject}` | in Rust only |
| POST | `…/tickets/:ticketId/assign` | in Rust only |

## `routes/dashboard/modules/tickets.ts`

29 routes, 9 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tickets/config` | in Rust only |
| GET | `…/tickets/support-hours-auto` | in Rust only |
| GET | `…/tickets/transcripts` | in Rust only |
| GET | `…/tickets/transcripts/:transcriptId` | in Rust only |
| DELETE | `…/tickets/transcripts/:transcriptId` | in Rust only |
| PATCH | `…/tickets/config` | in Rust only |
| POST | `…/tickets/config/send-embed` | in Rust only |
| POST | `…/tickets/config/setup` | in Rust only |
| GET | `…/tickets/macros` | in Rust only |
| POST | `…/tickets/macros` | in Rust only |
| PATCH | `…/tickets/macros/:macroId` | in Rust only |
| DELETE | `…/tickets/macros/:macroId` | in Rust only |
| GET | `…/tickets/signature` | in Rust only |
| PUT | `…/tickets/signature` | in Rust only |
| GET | `…/tickets/blacklist` | in Rust only |
| POST | `…/tickets/blacklist` | in Rust only |
| DELETE | `…/tickets/blacklist/:userId` | in Rust only |
| POST | `…/tickets/import/:step{scan/apply}` | in Rust only |
| GET | `…/tickets` | in Rust only |
| GET | `…/tickets/:ticketId` | in Rust only |
| POST | `…/tickets/:ticketId/message` | in Rust only |
| POST | `…/tickets/:ticketId/claim` | in Rust only |
| POST | `…/tickets/:ticketId/close` | in Rust only |
| POST | `…/tickets/:ticketId/reopen` | in Rust only |
| POST | `…/tickets/:ticketId/rename` | in Rust only |
| POST | `…/tickets/:ticketId/restore` | in Rust only |
| POST | `…/tickets/:ticketId/:archiveAction{archive/unarchive}` | in Rust only |
| POST | `…/tickets/:ticketId/:lockAction{lock/unlock}` | in Rust only |
| POST | `…/tickets/:ticketId/delete` | in Rust only |

## `routes/dashboard/modules/verification.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/verification` | in Rust only |
| PATCH | `…/verification` | in Rust only |

## `routes/dashboard/notificationInbox.ts`

6 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/dashboard/notifications/preferences` | in Rust only |
| PUT | `/api/dashboard/notifications/preferences` | in Rust only |
| POST | `/api/dashboard/notifications/read-all` | in Rust only |
| GET | `/api/dashboard/notifications` | in Rust only |
| PATCH | `/api/dashboard/notifications/:id` | in Rust only |
| DELETE | `/api/dashboard/notifications/:id` | in Rust only |

## `routes/dashboard/outgoingWebhooks.ts`

10 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/outgoing-webhooks` | in Rust only |
| POST | `…/outgoing-webhooks` | in Rust only |
| PATCH | `…/outgoing-webhooks/:webhookId` | in Rust only |
| DELETE | `…/outgoing-webhooks/:webhookId` | in Rust only |
| GET | `…/outgoing-webhooks/:webhookId/secret` | in Rust only |
| POST | `…/outgoing-webhooks/:webhookId/rotate-secret` | in Rust only |
| POST | `…/outgoing-webhooks/:webhookId/test` | in Rust only |
| GET | `…/outgoing-webhooks/:webhookId/deliveries` | in Rust only |
| GET | `…/outgoing-webhooks/:webhookId/deliveries/:deliveryId` | in Rust only |
| POST | `…/outgoing-webhooks/:webhookId/deliveries/:deliveryId/redeliver` | in Rust only |

## `routes/dashboard/predictions.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/predictions` | in Rust only |

## `routes/dashboard/publicTheme.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/public-theme` | in Rust only |
| PUT | `…/public-theme` | in Rust only |

## `routes/dashboard/pulse.ts`

2 routes, 11 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/pulse` | in Rust only |
| POST | `…/pulse/refresh` | in Rust only |

## `routes/dashboard/quests.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/quests` | in Rust only |
| POST | `…/quests` | in Rust only |
| PATCH | `…/quests/:questId` | in Rust only |
| DELETE | `…/quests/:questId` | in Rust only |

## `routes/dashboard/raidProtection.ts`

22 routes, 23 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/raid-protection/other-servers` | in Rust only |
| GET | `…/raid-protection` | in Rust only |
| GET | `…/raid-protection/file-rules` | in Rust only |
| POST | `…/raid-protection/file-rules` | in Rust only |
| DELETE | `…/raid-protection/file-rules/:ruleId` | in Rust only |
| PATCH | `…/raid-protection` | in Rust only |
| POST | `…/raid-protection/raidmode` | in Rust only |
| POST | `…/raid-protection/:sub{joinlock/dmlock}` | in Rust only |
| POST | `…/raid-protection/invite-emergency` | in Rust only |
| GET | `…/raid-protection/reports` | in Rust only |
| POST | `…/raid-protection/reports/:id/decision` | in Rust only |
| GET | `…/raid-protection/invite-requests` | in Rust only |
| POST | `…/raid-protection/invite-requests/:id/decision` | in Rust only |
| GET | `…/raid-protection/spam` | in Rust only |
| PATCH | `…/raid-protection/spam` | in Rust only |
| GET | `…/raid-protection/spam/samples` | in Rust only |
| POST | `…/raid-protection/spam/samples/:id/decision` | in Rust only |
| GET | `…/raid-protection/lineage/:userId` | in Rust only |
| POST | `…/raid-protection/lineage/:userId/quarantine` | in Rust only |
| GET | `…/raid-protection/audit` | in Rust only |
| POST | `…/raid-protection/audit/fix` | in Rust only |
| POST | `…/raid-protection/audit/fix-all` | in Rust only |

## `routes/dashboard/ranked.ts`

17 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/ranked` | in Rust only |
| PATCH | `…/ranked/config` | in Rust only |
| POST | `…/ranked/ladder/impact` | in Rust only |
| GET | `…/ranked/leaderboard` | in Rust only |
| GET | `…/ranked/global` | in Rust only |
| GET | `…/ranked/members/:userId` | in Rust only |
| POST | `…/ranked/members/:userId/adjust` | in Rust only |
| POST | `…/ranked/announce-channel` | in Rust only |
| POST | `…/ranked/tier-roles/provision` | in Rust only |
| DELETE | `…/ranked/tier-roles` | in Rust only |
| GET | `…/ranked/tier-roles/sync` | in Rust only |
| POST | `…/ranked/tier-roles/sync` | in Rust only |
| GET | `…/ranked/events` | in Rust only |
| POST | `…/ranked/events` | in Rust only |
| DELETE | `…/ranked/events/:eventId` | in Rust only |
| GET | `…/ranked/decay/preview` | in Rust only |
| POST | `…/ranked/decay/run` | in Rust only |

## `routes/dashboard/recruitment.ts`

10 routes, 16 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/recruitment/candidatures` | in Rust only |
| GET | `…/recruitment/panels` | in Rust only |
| POST | `…/recruitment/panels` | in Rust only |
| PATCH | `…/recruitment/panels/:panelId` | in Rust only |
| DELETE | `…/recruitment/panels/:panelId` | in Rust only |
| GET | `…/recruitment/candidatures` | in Rust only |
| PATCH | `…/recruitment/config` | in Rust only |
| PATCH | `…/recruitment/candidatures/:candidatureId` | in Rust only |
| DELETE | `…/recruitment/candidatures/:candidatureId` | in Rust only |
| GET | `…/recruitment/tutors` | in Rust only |

## `routes/dashboard/recruitmentForms.ts`

9 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/recruitment/forms` | in Rust only |
| POST | `…/recruitment/forms` | in Rust only |
| GET | `…/recruitment/forms/templates` | in Rust only |
| GET | `…/recruitment/forms/:formId` | in Rust only |
| PATCH | `…/recruitment/forms/:formId` | in Rust only |
| DELETE | `…/recruitment/forms/:formId` | in Rust only |
| POST | `…/recruitment/forms/:formId/regenerate-key` | in Rust only |
| GET | `…/recruitment/forms/:formId/script` | in Rust only |
| GET | `…/recruitment/forms/:formId/responses` | in Rust only |

## `routes/dashboard/reputation.ts`

7 routes, 7 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/reputation` | in Rust only |
| GET | `…/reputation/votes` | in Rust only |
| PATCH | `…/reputation/config` | in Rust only |
| DELETE | `…/reputation/votes/:userId` | in Rust only |
| GET | `…/reputation/members/:userId` | in Rust only |
| POST | `…/reputation/adjustments` | in Rust only |
| POST | `…/reputation/reset` | in Rust only |

## `routes/dashboard/satisfaction.ts`

4 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/satisfaction` | in Rust only |
| GET | `…/satisfaction/staff/:staffId/reviews` | in Rust only |
| GET | `…/satisfaction/trend` | in Rust only |
| GET | `…/satisfaction/reviews` | in Rust only |

## `routes/dashboard/schedules.ts`

5 routes, 8 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/schedules` | in Rust only |
| POST | `…/schedules` | in Rust only |
| PATCH | `…/schedules/:scheduleId` | in Rust only |
| DELETE | `…/schedules/:scheduleId` | in Rust only |
| POST | `…/schedules/:scheduleId/run` | in Rust only |

## `routes/dashboard/seasons.ts`

8 routes, 12 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/seasons` | in Rust only |
| POST | `…/seasons` | in Rust only |
| PATCH | `…/seasons/:seasonId` | in Rust only |
| DELETE | `…/seasons/:seasonId` | in Rust only |
| POST | `…/seasons/:seasonId/start` | in Rust only |
| POST | `…/seasons/:seasonId/end` | in Rust only |
| POST | `…/seasons/:seasonId/rewards/retry` | in Rust only |
| GET | `…/seasons/:seasonId/leaderboard` | in Rust only |

## `routes/dashboard/setup.ts`

1 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/setup` | in Rust only |

## `routes/dashboard/simulation.ts`

8 routes, 3 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/simulation` | in Rust only |
| PATCH | `…/simulation/config` | in Rust only |
| GET | `…/simulation/sessions` | in Rust only |
| GET | `…/simulation/sessions/:sessionId` | in Rust only |
| POST | `…/simulation/scenarios` | in Rust only |
| PUT | `…/simulation/scenarios/:scenarioId` | in Rust only |
| DELETE | `…/simulation/scenarios/:scenarioId` | in Rust only |
| PATCH | `…/simulation/scenarios` | in Rust only |

## `routes/dashboard/staffServer.ts`

8 routes, 10 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/staff-server` | in Rust only |
| POST | `…/staff-server` | in Rust only |
| GET | `…/staff-server/channels` | in Rust only |
| PATCH | `…/staff-server/:linkId` | in Rust only |
| DELETE | `…/staff-server/:linkId` | in Rust only |
| POST | `…/staff-server/:linkId/mappings` | in Rust only |
| DELETE | `…/staff-server/:linkId/mappings/:mappingId` | in Rust only |
| POST | `…/staff-server/:linkId/sync` | in Rust only |

## `routes/dashboard/suggestions.ts`

7 routes, 15 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/suggestions` | in Rust only |
| GET | `…/suggestions/list` | in Rust only |
| GET | `…/suggestions/:suggestionId/voters` | in Rust only |
| PATCH | `…/suggestions/config` | in Rust only |
| POST | `…/suggestions/:suggestionId/resolve` | in Rust only |
| DELETE | `…/suggestions/:suggestionId` | in Rust only |
| POST | `…/suggestions/refresh` | in Rust only |

## `routes/dashboard/telemetry.ts`

2 routes, 4 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/dashboard/telemetry` | in Rust only |
| ALL | `/api/dashboard/telemetry` | in Rust only |

## `routes/dashboard/tournaments.ts`

22 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/tournaments` | in Rust only |
| GET | `…/tournaments/:tournamentId` | in Rust only |
| POST | `…/tournaments` | in Rust only |
| PATCH | `…/tournaments/:tournamentId` | in Rust only |
| DELETE | `…/tournaments/:tournamentId` | in Rust only |
| POST | `…/tournaments/:tournamentId/publish` | in Rust only |
| POST | `…/tournaments/:tournamentId/start` | in Rust only |
| POST | `…/tournaments/:tournamentId/reopen` | in Rust only |
| POST | `…/tournaments/:tournamentId/cancel` | in Rust only |
| POST | `…/tournaments/:tournamentId/entrants` | in Rust only |
| POST | `…/tournaments/:tournamentId/entrants/bulk` | in Rust only |
| PUT | `…/tournaments/:tournamentId/entrants/:entrantId/withdrawn` | in Rust only |
| POST | `…/tournaments/:tournamentId/entrants/:entrantId/members` | in Rust only |
| DELETE | `…/tournaments/:tournamentId/entrants/:entrantId/members/:userId` | in Rust only |
| PUT | `…/tournaments/:tournamentId/entrants/order` | in Rust only |
| PATCH | `…/tournaments/:tournamentId/entrants/:entrantId` | in Rust only |
| DELETE | `…/tournaments/:tournamentId/entrants/:entrantId` | in Rust only |
| PUT | `…/tournaments/:tournamentId/results/:phase/:stage/:round/:position` | in Rust only |
| DELETE | `…/tournaments/:tournamentId/results/:phase/:stage/:round/:position` | in Rust only |
| PUT | `…/tournaments/:tournamentId/schedule/:phase/:stage/:round/:position` | in Rust only |
| GET | `…/tournaments/:tournamentId/history` | in Rust only |
| POST | `…/tournaments/:tournamentId/history/:changeId/undo` | in Rust only |

## `routes/dashboard/updates.ts`

5 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/patch-notes` | in Rust only |
| PUT | `…/patch-notes` | in Rust only |
| GET | `/api/dashboard/updates` | in Rust only |
| POST | `/api/dashboard/updates/:id/vote` | in Rust only |
| POST | `/api/dashboard/updates/:id/feedback` | in Rust only |

## `routes/dashboard/visionRoutes.ts`

12 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| POST | `…/raid-protection/jail/provision` | in Rust only |
| GET | `…/raid-protection/jail/members` | in Rust only |
| GET | `…/raid-protection/vision` | in Rust only |
| GET | `…/raid-protection/vision/blocks` | in Rust only |
| POST | `…/raid-protection/vision/lists` | bot memory |
| PATCH | `…/raid-protection/vision/lists/:id` | bot memory |
| DELETE | `…/raid-protection/vision/lists/:id` | bot memory |
| GET | `…/raid-protection/vision/images` | in Rust only |
| POST | `…/raid-protection/vision/images` | bot memory |
| PATCH | `…/raid-protection/vision/images/:id` | bot memory |
| DELETE | `…/raid-protection/vision/images/:id` | bot memory |
| POST | `…/raid-protection/vision/reviews/:id` | in Rust only |

## `routes/dashboard/welcomeExperiments.ts`

8 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/welcome-experiments` | in Rust only |
| POST | `…/welcome-experiments` | in Rust only |
| GET | `…/welcome-experiments/:experimentId/results` | in Rust only |
| PATCH | `…/welcome-experiments/:experimentId` | in Rust only |
| POST | `…/welcome-experiments/:experimentId/start` | in Rust only |
| POST | `…/welcome-experiments/:experimentId/stop` | in Rust only |
| POST | `…/welcome-experiments/:experimentId/ship` | in Rust only |
| DELETE | `…/welcome-experiments/:experimentId` | in Rust only |

## `routes/dashboard/widget.ts`

6 routes, 6 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/widget` | in Rust only |
| POST | `…/widget/rotate-token` | in Rust only |
| POST | `…/widget/activate` | in Rust only |
| POST | `…/widget/deactivate` | in Rust only |
| POST | `…/widget/refresh` | in Rust only |
| POST | `…/widget/refresh-all` | in Rust only |

## `routes/dashboard/workflows.ts`

10 routes, 14 tables.

| | Route | Needs |
|---|---|---|
| GET | `…/workflows/executions` | in Rust only |
| GET | `…/workflows/executions/:executionId` | in Rust only |
| POST | `…/workflows/validate` | in Rust only |
| POST | `…/workflows/test` | acts on Discord |
| GET | `…/workflows` | in Rust only |
| POST | `…/workflows` | in Rust only |
| GET | `…/workflows/:workflowId` | in Rust only |
| PUT | `…/workflows/:workflowId` | in Rust only |
| POST | `…/workflows/:workflowId/toggle` | in Rust only |
| DELETE | `…/workflows/:workflowId` | in Rust only |

## `routes/error.ts`

1 routes, 1 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/report-error` | acts on Discord |

## `routes/feedback.ts`

7 routes, 5 tables.

| | Route | Needs |
|---|---|---|
| POST | `/api/report-feedback` | acts on Discord |
| GET | `/api/feedback/mine` | in Rust only |
| GET | `/api/feedback/:id` | in Rust only |
| GET | `/api/feedback/:id/attachments/:attachmentId` | in Rust only |
| POST | `/api/feedback/:id/messages` | acts on Discord |
| GET | `/api/admin/feedback` | in Rust only |
| POST | `/api/admin/feedback/:id/status` | acts on Discord |

## `routes/user.ts`

14 routes, 22 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/me` | in Rust only |
| GET | `/api/user/rank-card` | in Rust only |
| PUT | `/api/user/rank-card` | in Rust only |
| POST | `/api/user/rank-card/preview` | draws an image |
| GET | `/api/user/servers` | in Rust only |
| GET | `/api/user/guilds` | in Rust only |
| GET | `/api/user/member-guilds` | in Rust only |
| GET | `/api/user/me/birthdays` | in Rust only |
| PUT | `/api/user/me/birthdays/:guildId` | in Rust only |
| DELETE | `/api/user/me/birthdays/:guildId` | in Rust only |
| GET | `/api/user/me/tournaments` | in Rust only |
| GET | `/api/user/me/tickets` | in Rust only |
| GET | `/api/user/me/tickets/:ticketId` | in Rust only |
| POST | `/api/user/me/tickets/:ticketId/reply` | in Rust only |

## `routes/wrapped.ts`

12 routes, 45 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/wrapped/guilds/:guildId/status` | in Rust only |
| GET | `/api/user/wrapped/status` | in Rust only |
| GET | `/api/user/wrapped/guilds/:guildId/reactions` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/me` | reads Discord |
| GET | `/api/user/wrapped/global` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/server` | reads Discord |
| GET | `/api/user/wrapped/guilds/:guildId/staff` | reads Discord |
| POST | `/api/user/wrapped/guilds/:guildId/me/share` | reads Discord |
| DELETE | `/api/user/wrapped/guilds/:guildId/me/share` | in Rust only |
| PUT | `/api/user/wrapped/guilds/:guildId/visibility` | reads Discord |
| GET | `/api/public/wrapped/share/:token` | in Rust only |
| GET | `/api/public/wrapped/server/:guildId` | reads Discord |

## `routes/wrappedAnnounce.ts`

2 routes, 2 tables.

| | Route | Needs |
|---|---|---|
| GET | `/api/user/wrapped/guilds/:guildId/announce` | in Rust only |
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
