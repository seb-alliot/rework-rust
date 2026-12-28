# Svelte component migration inventory

The source inventory contains 503 Svelte components under
`apps/dashboard/src/lib/components/`. The Tera equivalents are organized by
domain under `templates/components/`; their styles are under
`static/components/`. Tera renders prepared data and markup. Values that need
locale formatting, sorting, chart geometry, or timezone conversion must be
prepared by Rust before rendering.

## Converted to Tera

These are the current Tera component templates, grouped by domain:

- **Actions:** `actions/{button,filters,menu,segmented,tabs}`
- **Admin:** `admin/{ai_gallery,ai_training,analytics_actions,analytics_failure,audit_line,badge,ban_instance,banned_word,bars,billing_panel,brand_panel,card,content_mix,curve_cards,facts,feature_page_editor,feedback_panel,found_picture,global_account,heatmap,linked_group,list_tools,new_brand,search_form,server_action,server_drawer,server_line,server_members,server_panel,server_sheet,sorted_heading,stat,still_figures,support_pick,tiles,wrapped_announcement}`
- **Aegis:** `aegis/{member_climate_card,scale}`
- **Analytics:** `analytics/{bar_list,chart_card,figures,kpi_tile,live_panel,metric_tabs,ring,rising_words,series_chart,share_bar,skeleton,sparkline,tag_joins_card,trend_chart}`
- **Announcements:** `announcements/preview`
- **Announcements to every server:** `broadcast/{centre,channels,draft,history,pictures,windows}` (`/admin/broadcast`)
- **Birthdays:** `birthdays/{extra_message,live_preview,status_panel}`
- **Channels:** `channels_management/{by_channel,pinned_messages,counters,honeypot,access_requests,temp_voice,temp_voice_generators,open_temp_channels,auto_threads,thread_panels,unread}`
- **Data:** `data/{badge,booster_badge,emoji_text,icon,identity_card,list_row,metric_card,offer_card,server_header,server_tag,skeleton,stat,user}`
- **Dashboard:** `dashboard/{activity_card,figures_row,health_card,journal_table,log_field,member_card,menu_page,module_off,module_switch,notification,page_header,reason,score,server_icon,setup_card,sidebar,todo_list,todo_task,topbar,trader,update,wellbeing_agenda}` (page-specific components; sidebar/topbar behavior is supplied by their small JS modules)
- **Discord:** `discord/{button_message_preview,embed_preview,message_preview,scope}`; `discord/conversation` (a
  conversation the bot kept, from `shared/discord_conversation.rs`, read as Markdown by `conversation.js`)
- **Economy:** `economy/{black_market,currency,difficulties,items,pace_figures,players,reset,settings,shop,shop_forms}`
- **Game:** `rpg/{adventures,bestiary,dungeons,fields,fishing,guilds,monster_form,quests,raid,recipes,switch,titles}`, `rpg/tower/{clan,map_editor,overview,rewards,rules,shared,simulator,tower}`
- **Feedback:** `feedback/{callout,empty_state,inline_feedback,instance_blocked_banner,missing_page,privacy_notice,simple_mode_notice,discord_events_notice}`
- **Forms:** `forms/{amount_range,choice,choice_cards,duration_presets,field,file_groups,filter_select,image_file,macro_field,member_search,mode_switch,multi_select,native_choice,number_field,optional_color,options,role_rights,save_bar,runique_field,searchable_select,settings_row,step_slider,text_field,toggle,usual_or_own}`
- **Layout/navigation:** `layout/{list_group,modal,section_card}`; `navigation/{breadcrumbs,page_tabs}`
- **Login/staff:** `login/dashboard_sketch`; `staff/warn_meter`
- **Management centre:** `management/{access,channels,holder,member_file,move,overview,rights_form,search}`
- **Onboarding:** `onboarding/{action,build_sequence,choice_card,choices,count_up,discord_embed,discord_text,info_tip,kotbo_mark,live_preview,mcp_copy,recovered_content,resume_prompt,screen,toggle_card,track_tip}`
- **Planning:** `planning/{block,details,forms,poster,share,side,toolbar,views}`; scripts in
  `pages/dashboard/staff/planning/`: `planning` (draws again in place), `drag`, `bubble`, `forms`,
  `poster` (the month in an image), `share`
- **Public pages:** `public/preview` (dressed by `pages/dashboard/configuration/public_pages/public_pages_preview.js`)
- **Logs:** `logs/automod_triggers`, `publication`, `structural_changes`
- **Lotteries:** `lotteries/card`, `form`, `form_rows`, `members`, `overview`, `sales`
- **Quests:** `quests/reward`
- **Sanctions:** `sanctions/selected_rule_chips`
- **Levels:** `member_levels/{announcements,gains,import,leaderboard,presets,progression}`
- **Member sheet:** `member_sheet/timeline`, with `data/identity_card` and `aegis/member_climate_card`
- **Sheets of a channel and of a server:** `channel_sheet/{activity,messages,settings}`, `server_sheet/{parts,overview,members,moderation}`,
  `analytics/sheet_parts`; a name that opens one is a `data/sheet_link` (`page_links::{channel_sheet,server_sheet}` gives its address)
- **Detailed file of a member:** `member_case/{facts,rail,summary,identity,activity,messages,logs,sanctions,arrivals,accounts,wellbeing,dialogs}`,
  with `interaction_tree.js` (the graph of `InteractionTree.svelte`), `sanctions/dossier` and `staff/member_file`
- **Search over the whole screen:** `forms/search_focus` (`SearchFocus.svelte`): its dialog takes the filters and the
  results of the page while it is open. Used by the messages and the logs of the detailed file
- **Our own routes:** a page calls their function, `read_answer(evaluations::read(visit.engine(), visit.member.clone()))` of `shared/route_answers.rs`, and `ask_bot` only for what the bot still answers
- **Notices, confirmation:** `feedback/notices` (`notices.success`, `confirms` of `kotbo/notices`), in place of the browser's own boxes
- **Boxes to check:** `forms/checkbox`, in a list that a script keeps in order; `forms/toggle` for a setting
- **Dates:** `data/local_date` (`local_date`, `dated_text`), written again where the browser is by `shared/dates/local_dates.js`
- **Seasons:** `seasons/announcement_preview`, `head`, `prize_rows`, `prizes`, `standings`
- **Clans:** `clans/{clan_list,clan_form,rebalance,seasons,points,bets,danger_zone}` (the tabs of `/clans`, one address each), with
  `pages/dashboard/leveling/clans/{clan_list,rebalance,seasons,points,bets}.js` (the task under way read again every five
  seconds; the plan of a rebalancing; the quick dates of a season; the points a level is worth and those given by hand;
  a debt cleared with or without what is still staked)
- **Outside the dashboard:** `pages/my_servers/` (`/servers`: the list read at `/api/user/servers` and drawn by
  `static/pages/my_servers/`, the bot added from it), `pages/evidence_file/` (`/sanction-evidence/{id}`: the signed link
  asked to the bot by the page itself), `pages/public_profile/` (`/profile/{id}`
  for who has no dashboard; the dates written by `pages/public_profile/public_profile.js`).
- **Signing in, « Mon espace » and `/`:** `pages/login/` (`/login`: where a visitor of the dashboard is sent, with
  `?returnTo=`), `pages/member_space/` (`/me`: the profile, birthdays, tournaments, tickets and rank card of who has no
  dashboard, and the site pages they may edit), `pages/last_server/` (`/`: the server kept in `kotbo_guild_id`, by
  `pages/last_server/last_server.js`, else the first one, else `/me`), each with its scripts in its folder of `static/pages/`
- **A server's public pages:** `pages/public_pages/{form,appeal,transcript,support,verification}` (`/form/{id}`,
  `/appeal/{guild_id}`, `/transcripts/{id}`, `/support/{guild_id}`, `/support/track/{token}`, `/verify/{guild_id}/{token}`),
  each with its script in `static/pages/` (`public_form.js`, `public_appeal.js`, `transcript.js`, `support.js`,
  `verification.js`) which reads the API by its address as the Svelte page did. `shared/public/public_look.js`
  (`kotbo/public-look`) dresses them: the theme of a form, the look of a server's pages, the custom CSS adopted as a
  sheet without a `<style>`. `components/public/shell.html` is `PublicShell.svelte`: header, language, theme and footer
  around a public page, named and dressed by `openShell`. A transcript is drawn by `components/discord/conversation.html`
  on the server, its days and times written again by the browser where it is
- **Under a server's own address:** `pages/public_pages/server/` (`/{guild_id}/…`), whose `opened` answers 404 to what isn't
  17 to 19 digits, draws the link previews and sends to the server's site what it shows itself. `leveling`, `prestige`,
  `giveaways`, `lotteries`, `news`, `bracket` (`TournamentFollow` in `followed.rs` and `pages/public_server/bracket/bracket.js`),
  `clans/{war,rpg,board}` (`/clan`, `/rpg`, `/clan-rpg`, the lists they share by theme) and `events/{tournament,quiz}`,
  which have a header of their own. Shared by them: `components/public/{state,face}.html`,
  `components/public_server/{giveaways,lotteries,clans,adventures,events}.html`, `components/public/content.css`.
  `shared/public/server_page.js` opens the frame, keeps the clocks (`data-until`), reads the page again (`data-refresh`, in
  seconds) and writes the search in the address (`data-page-search`); `shared/public/list_search.js` searches a list already
  there; `shared/files/board_image.js` saves the board of a tournament as an image, here and in `/events/control`
- **The console of the bot's administrators:** `pages/administration/` (`/admin`, one crate for each section, what they share in `frame/`; `no_access.rs` answers who
  doesn't administer the bot). `visit.rs` lets an administrator in and asks the bot and our own routes, `console.rs` is the frame (`AdminShell.svelte` and `adminNav.ts`, drawn by
  `layouts/administration.html`), `figures.rs` writes the numbers (`format.ts`) and holds what
  `components/admin/{tiles,bars,facts}.html` show. In `static/pages/administration/`, one folder for each page
  and `shared/` for what several pages use: `console.js` follows the health of the
  bot, `followed_servers.js` reads the page again when the bot joins or leaves a server and every `data-refresh` seconds,
  `servers.js` searches and sorts the list and opens the drawer `?open=`. For the other lists, `AdminToolbar.svelte` is
  `components/admin/list_tools.html`, made by `searched_list.rs` and worked by `searched_list.js`, over a table of
  `components/admin/list.css`; `opened_drawer.js` is the drawer alone. `local_hours.js` writes hours where the browser is.
  `audit.js` opens a line from the `<template>` that came with it and joins the days of the lines added; `wrapped.js`
  plays a Wrapped with `pages/wrapped/experience.js`, as the pages of the members do. `shared/navigation/shown_panels.js` goes between
  panels that all came with the page (`data-shows-panels`, `data-panel`). `typed_search.js` searches a list on the server as
  one types, `components/admin/search_form.{html,js}` once it is validated; `opened_line.js` opens what a line holds in its
  `<template>`. `searched_list.js` also sorts its table (`sorted_heading.html`) and leaves out the rows `data-idle`.
  `still_figures.html` is a `MetricTabs` that opens nothing. `ai_supervision.js` reads its figures and its training again
  alone, with `?only=`
- **The announcements to every server:** `pages/administration/broadcast/` (`/admin/broadcast`): its five views come with the
  page, so that a draft outlives a look at the others, and `?open=` shows the report of one. In
  `pages/administration/broadcast/`, `compose.js` holds the draft, checks it, tries it and sends it,
  `preview.js` draws it as Discord does, `text_tools.js` writes the Markdown and the emojis, `pictures.js` takes and
  checks the images, `channels.js` sets the sources and the channel of each server, `history.js` the templates and the
  announcements already sent
- **The statistics of the console:** `pages/administration/analytics/` (`/admin/analytics` and `/admin/analytics/{view}`,
  `Analytics.svelte`, `DashboardUsageTab.svelte` and `ModulesTab.svelte`): a file and a template for each view, `mod.rs`
  for the period, the comparison and the export they share (`components/admin/analytics_actions.html`), `names.rs` for
  what the counted pages and modules are called. An unknown view shows the acquisition. In
  `static/pages/administration/analytics/shared/`, `exported_file.js` downloads the CSV and says how it went, `kept_filters.js`
  carries the period and the comparison to the next view. `components/admin/server_drawer.html` is the servers of a
  segment (`?open=`). `searched_list.js` cuts a long table to its first rows with `data-first` and `data-shows-every`
- **The page for an address that leads nowhere:** `pages/not_found.rs`. The routes of the pages go through `page()` of
  `routes/dashboard/mod.rs`, which shows it instead of an empty 404. Under `/admin`, `administration/frame/not_found.rs`
  answers every address no route has, inside the console; elsewhere `src/frontend` still does. Both show
  `components/feedback/missing_page.html`
- **The command palette (Ctrl K):** `layout/{command_palette,page_tabs,page_words}.rs` list the pages (`/palette`,
  `/dashboard/{guild_id}/palette`), `components/navigation/{command_palette,palette_search}.js` read them once and search them
  with `search_index.json`, a copy of `searchIndex.json` of the Svelte dashboard, to copy again when that one is generated.
  Both layouts hold it, with the feedback window (`components/feedback/feedback_dialog`) it opens
- **A shared Wrapped:** `pages/public_pages/wrapped` (`/w/{token}`, `/w/s/{guild_id}`), read by `pages/wrapped/shared_wrapped.js` and
  played by the modules of `pages/wrapped/` (its slides in `slides/`, what is shared of it in `sharing/`;
  named `kotbo/wrapped-…` in the import map):
  `experience` (`WrappedExperience.svelte` and its recap card), `player` (`StoryPlayer.svelte`), `slides` (`MemberSlide`,
  `ServerSlide`, `SmallSlide`, `TrailerSlide` and what they are made of), `stories`, `sound`, `recap`, `share`,
  `share_images`, `portal`, `art`, `texts`. The markup of the player and the recap is in `<template>`s of
  `components/wrapped/parts.html`, the portal's in `components/wrapped/portal.html`
- **The member's Wrapped:** `pages/my_wrapped` (`/wrapped`, `?guild=`) is `Wrapped.svelte`: the server gives the state,
  the servers and the covers, `pages/wrapped/my_wrapped.js` reads each Wrapped when it is played. The modules above get what is
  the member's as `own`: `sharing` (`ShareSheet.svelte`), `discord` (`DiscordSendModal.svelte`), `compare`
  (`CompareSheet.svelte`), `reactions` (`ReactionBar.svelte`); `slides` also has `GlobalSlide` and `StaffSlide`. Once it
  is open, `components/dashboard/wrapped_invite.js` shows its link in the menu and in the top bar of small screens, opens
  the portal from it, and puts `WrappedBanner` above the page. `WrappedAnnounceCard` is in
  `pages/dashboard/configuration/public_pages`, saved at each change by `wrapped_announce.js`
- **The setup of a server:** `pages/dashboard/onboarding/` is `Onboarding.svelte` and `WizardShell.svelte`, at
  `/dashboard/{guild_id}/onboarding`. Until the setup ends, `Visit` (`pages/dashboard_frame/visit/member_visit.rs`) sends every other
  page of the server there; then the address leads to the dashboard. The page draws what is around the
  screens and gives the lists the scripts follow (`step_list.rs`, `track_list.rs`, `theme_list.rs`) with the state
  the server kept; `?screen=<name>` answers one screen, `steps/<name>.rs`. In `pages/dashboard/onboarding/`:
  `wizard.js` (where the member is and what they answered, in the browser and on the server), `server.js` (what the
  bot sees of it), `mapping.js`, `screens.js` (asks for a screen, runs its script), `saves.js`, `rewards.js` (sounds and
  confetti), `quick_setup.js` (what a step and the express setup both write, from `quick_setup.rs`), `shell.js`, and a
  script by screen in `steps/`. Written: `tracks`, `theme`, `migration` (what another bot left, its two steps), `map-access`
  (which channel is what) and `structure` (what the bot lays out, shown by `build_sequence.js` while it works),
  `levels`, `economy`, `economy-shop`, `animation` (the quests), `animation-drops`, `mcp` (the key is only in the answer
  that makes it, `_mcp_key.html`) and `checkout` (`CheckoutStep.svelte` and `RecapSummary.svelte`; the plan is paid for at the
  address of the billing page, whose crate gives the prices). `components/onboarding/live_preview.js` writes the preview of a step at each answer
- **Asking to confirm:** `confirms` and `asks` of `shared/messages/notices.js` (`kotbo/notices`), or `data-confirms` on what
  `shared/forms/declared_actions.js` runs, open the window of `components/feedback/notices.html`. `offer` opens
  the same window on a text to copy
- **Notices:** `notices.success`, `error`, `warning` and `info`; one said just before the page reloads is said again
  after it. What `declared_actions.js` runs warns when it fails (`data-warning-tone` for another tone). No page calls the
  browser's own `alert()`, `prompt()` or `confirm()`
- **The editor of a site page:** `pages/dashboard/community/site/page_editor` (`/site/edit/{page_id}`) gives the
  addresses, the member and the texts; `pages/dashboard/community/site_page_editor/page.js` is `SitePageEditor.svelte` and
  reads the site, the page and the catalogue from the bot. Beside it, one module per Svelte component: `site_editor.js`
  (`SiteEditor`), `add_panel.js`, `section_inspector.js`, `node_settings.js` (`NodeConfigModal`), `asset_picker.js`,
  `image_sources.js`, `agent_lock.js`; and the TypeScript files with their types removed, their logic untouched:
  `slash_menu.js`, `section_commands.js`, `section_presets.js`, `site_blocks.js`, `site_nodes.js` (its parts, like
  those of `page.js` and `site_editor.js`, are in the folder of the same name), and
  `pages/dashboard/community/site_page_editor/site_format/` (`kotbo/site`, the `site` folder of `packages/shared`). TipTap, ProseMirror and Yjs come from one
  file, `vendor/rich_editor.js` (`kotbo/rich-editor`), built from `static/vendor/rich_editor_entry.js`: **build it
  again each time that entry or a version of those libraries changes**, and convert the TypeScript files again when the
  bot's change. The editor is made with `injectCSS: false`, TipTap's rules being in `site_canvas.css`. `texts.js` is the
  `m` of the Svelte dashboard over the texts the page gives in `data-said`; `notices.js` stands for the toasts and the
  confirmation window.
- **User settings:** `user_settings/{preferences,widget}` (the two tabs of `/userSettings`), with
  `pages/dashboard/general/user_settings/{preferences,widget}.js` and `shared/messages/notification_sounds.js` (the preferences the browser keeps
  under the keys of the Svelte dashboard, shown and saved; the four sounds, played on `kotbo:play-sound`; the card
  turned on and off and its token) and `shared/look/theme.js`, which applies the looks on every page (`kotboLooks`)
- **Welcome:** `welcome/{message,auto_roles,thread,thread_step,thread_page,experiments}` (the tabs of `/announcement`, also
  opened as `/welcome`; `message` is the arrival, the departure and the boost), with
  `pages/dashboard/communication/welcome_messages/{message_form,auto_roles,thread_forms,thread_menu_preview,experiments}.js`
  (a ready message and its preview; the three rules kept as the form says and the role of the tag written in the
  protection too; the sequence and the menu checked before they leave, the roles that replace one another; the menu as
  Discord shows it; the letters and shares of the versions of a test)
- **Site:** `site/{funnel_card,template_thumb}` (`template_thumb` takes server-resolved theme tokens and section silhouettes)
- **Staff:** `staff/{grade_chip,hierarchy_icon,staff_avatar}`; those of `/staff-management`:
  `staff/{activity,blacklist,directory,member_file,member_forms,org_chart,polls,roles,roles_forms,warnings,write_forms}`, with
  `pages/dashboard/staff/staff_management/{staff_directory,member_dialogs,roles_tab,org_chart,org_canvas}.js` (the views of the directory, kept in
  `localStorage`; the member a dialog is opened for; a grade moved by its handle, the live preview of a pole; the chart's
  type, layout, edit mode and exports; the free canvas). Shared: `kotbo/staff-moves` (`staff_moves.js`, how a grade, a pole
  or a member is moved) and `kotbo/xlsx` (`shared/files/xlsx_file.js`, a one-sheet `.xlsx` written without a library)
- **Integrations:** `integrations/linked_server`; **campaigns:** `campaigns/step`
- **Rules:** `regulation/{arrival,articles,captcha,identity,publication}`
- **Forms:** `custom_forms/{builder_question,builder_tools,card,form_preview,panels,response_list,statistics}`; **alerts:** `alerts/switch`
- **Reputation:** `reputation/{adjustment,history,overview,settings,tiers}`
- **Starboard:** `starboard/{card,entries,message_preview,overview,settings}`
- **Suggestions:** `suggestions/*`, with `message_preview`
- **Nicknames:** `nickname_moderation/{checks,exceptions,words}`
- **Tickets:** `tickets/recording_notice_preview`; those of `/tickets`: `tickets/{inbox,performance,reviews,macros,blacklist,transcripts,settings}`
  (`reviews` is also the whole of `/ticket-reviews`), with `pages/dashboard/staff/tickets/{inbox,search_list,ban_form,macros,transcripts,ticket_settings,ticket_import}.js`
- **Tutoring:** `tutoring/{card,home,programs,period}`, with `pages/dashboard/staff/tutoring/tutoring.js`
- **Tournaments:** `tournaments/{champion,draw,entrant_label,final_standings,match_card,mini_graph,progress_bar,standings}`;
  the board: `{board,board_card,board_tab,cards,entrant,lobby_card,rounds,table,tree}` (`board.js` lights up an
  entrant and turns the rounds on a phone); the sheet: `{duel_sides,entrant_dialogs,entrants,hand_layout,history,match_form,sheet,start_form,to_play,write}`;
  the studio: `{branch,choice,details,format,format_picker,phase_editor,schema,setting,studio}`
- **Triggers/workflows:** `workflows/step_message_preview`
- **Wrapped:** `wrapped/{emoji,fill,foot,global_slide,hero,lead,logo,rank,ring,stack,sticker}` (sticker outline is precomputed)

Some templates are reusable presentation building blocks rather than a strict
one-file-to-one-Svelte mapping. Several require preformatted values or
precomputed SVG/graph coordinates by design.

## Pages of the dashboard

Written in Tera under `/dashboard/{guild_id}`, 47 with the home. `IN_TERA`
(`src/pages/tools/page/page_links/mod.rs`) lists their addresses; every other
link opens the Svelte page.

The files are grouped as in the menu, with the same folder and the same name in
Rust, in the templates, in the styles and in the scripts:

- `general/`: `home/` (the blocks the member laid out, `bentoLayout`, drawn by `blocks.rs` from the only answers they need: `layout.rs` lists them with who may see each; `?layout=channels-1-2,…` answers some alone in `home_blocks.html`, for `home.js` that moves, resizes and imports them (`?importPreset=`); `components/home/`), `kotbo_updates`, `notifications`, `server_analytics` (`/analytics/{view}`: every view of `sections.rs` drawn by the server from `?period=&from=&to=&compare=&channel=&role=&type=&tag=&tenure=&nostaff=&bots=`; alerts and reports in `automation.rs`, each rule in its own dialog; the saved views as links in `saved_views.rs`; the export written in the browser by `components/analytics/export.js` from the addresses of `export.rs`; the search Ctrl J and its small report in `components/analytics/questions/`; the sheets `/analytics/channels/{id}/{tab}`, `ChannelDetailsModal.svelte`, `/analytics/categories/{id}/{tab}`, `CategoryModal.svelte`, over the period of the page, and `/analytics/servers/{id}/{tab}`, `ServerDetailsModal.svelte`, as pages in `channels/channel_sheet/`, `channels/category_sheet/` and `server_sheet/`; one crate for each group of views, what they share in `frame/`, the page in `page/`; what the bot refuses is said by `shared/refusal_texts.rs`, its codes by `shared/refusal_codes.rs`), `server_pulse`,
  `server_setup` (`ServerTemplatePanel.svelte` is `server_setup/structure.rs`, asked for by `server_setup.js` as `?part=structure`; `components/server_structure/`), `ticket_reviews`
- `moderation/`: `activity_log`, `custom_forms` (with the builder of a form, its
  responses, their statistics and their file), `discord_logs`, `invitations` (`/invitations/{,sources,top,suspensions}`:
  the links filtered and sorted by the server (`?q=&status=&sort=&order=`), a provenance named in place by `?source=`;
  the sheet of a link `?invite=` (or the old `/invitations/{code}`) with its views `?view=` over `?days=`,
  the invited filtered by `?jq=&jstatus=&jsort=&jpage=`; copying and the CSV/XLSX exports in `invitations.js`),
  `member_list`, `member_sheet/` (`/members/{id}?section=summary|timeline|relations|profile`: who they are in a column;
  the statistics by `?metric=`, the timeline by `?category=&before=`, its next page asked with `part=1` and added by
  `member_sheet.js`), `member_case/` (`/members/{id}/case/{tab}`: the detailed file, `MemberCaseModal.svelte`, as a page;
  only the tab opened asks for its data; the logs are filtered by `member_case.js`, the follow-up of the cell read on a
  click by `member_wellbeing.js`, a report opened by `?sanction=`), `message_search`, `server_events`, `event_editor/` (`/events/edit/{id}`: one form saved as a whole by
  `PATCH /events/{id}`, its sections in `components/events/`, the dates, the lines and the options of the questions
  reshaped by `event_editor.js`), `event_control/` (`/events/control/{id}?tab=`: two parts read again on
  `events_updated`; the board of a tournament laid out by `tournament_board.rs` and drawn as one SVG, exported and
  scored from `event_control.js`)
- `security/`: `settings_cards.rs` (settings as cards of rows, drawn by `components/security/settings_cards.{html,css,js}`,
  their conditions settled on the server by `settle`; a card may have a switch in its header that shows `when_on`),
  `double_accounts/` (`/security/accounts/{,detections,network,verification,config,automod}`: the links by `?status=`, the 200 suspects filtered and sorted by the server (`?q=&presence=&risk=&signal=&alts=&sort=&dir=`), the report in a dialog `?report=`, the map laid out by `double_accounts_network.js`, the identity check of `regulation/identity.html` with the warns, the role rights, the journal of Discord's AutoMod of `moderation/discord_logs/automod_triggers.rs`), `aegis/` (`/security/aegis?sub=settings|review|modules`: `/aegis`, the review by default while some wait, the detections by `?status=` and `?pages=`, the scale and the test of a sentence drawn by `aegis.js`, the question of the training asked in a dialog before the first start), `automod_filters/` (`/security/filters/{,discord,security,exceptions}`, the cards of `/automod` in columns), `tag_automod/` (`/security/filters/tags`: each part a form saved as it changes, `?templates=1`, `?events=` for more of the journal, the scan of the server and the assistant of a rule `?rule=new|{id}&template=` in `components/tag_automod/`, `kotbo/tag-automod` in the import map), `automod_simulator/` (`/security/filters/simulator?rule=`: the fields from the saved settings, the POST `/automod/simulate` reshaped and its report drawn by `automod_simulator.js`; « Appliquer » saves the rule in `/automod` at once), `emoji_bans/` (`/security/filters/emojis`: `/emoji-bans`, servers searched with `?q=`, their emojis opened with `?source=`, the sanction of the next additions sent with each), `behavioral_filter/` (`/security/filters/behavioral`: `/raid-protection/spam`, its thresholds over 14 days counted again by `behavioral_filter.js`, the detections to judge, `?shown=1` for all), `anti_raid/` (tabs at `/security/anti-raid/{tab}`, its settings as such cards;
  Shield and the switches of emergency in `shield.rs`, the queues and lineage `?user=` in `queues.rs`, Kotbo Vision
  `?list=` in `vision.rs`, upload and quarantine preview in `anti_raid.js`), `nickname_moderation`, `server_filters` (`filter_tabs` holds their tabs), `quick_setup`
  (the protection levels: the AutoMod filters by the form, the anti-raid by its part
  `data-also-writes`; tiles in `components/security/level_tiles.html`), `overview` (the audit at `/security`: its
  filters are links, `?severity=`, `?category=`, `?resolved=1`), `sanctions/` (`/security/sanctions/{,settings,appeals,automod,admin-approval}`:
  the history filtered and sorted by the address (`?q=`, `?sort=field.asc|desc` repeated, one key per column filter), the grouped
  actions, the export and the import (JSON, CSV and XLSX read in the browser) in `sanctions/*.js`; the sanction file `?sanction=`
  with its report or its form (`&edit=1`), transcripts and Discord messages attached by `report_form.js`; the deleted sanctions;
  the scales edited by `scales.js` and sent by `data-then` after the settings; the appeals `?view=queue|history|config|blacklist`
  and `?appeal=`, decided by `appeals.js`; the permissions waiting for an administrator `?view=history`, `?request=`)
- `economy/`: `lotteries`, `marketplace`, `quests`, `rpg` (recipes,
  bestiary, dungeons, fishing, raid, quests, titles, journeys, guilds, and
  the tower with its map editor and its simulator), `server_economy` (and its quick setup,
  `/economy-setup`, whose preset cards share `components/forms/preset_cards.css`
  with the leveling presets)
- `leveling/`: `member_levels`, `seasons`
- `community/`: `birthdays`, `game_channels`, `reputation`, `starboard`,
  `suggestions`, `tournaments` (with its studio), `workflows` (`/triggers` and
  `/workflows`: the list and the run journal by `list.js`; the sentence editor
  `editor.js` + `recipe_editor.js` + `fields.js`, opened by `?template=`,
  `?edit=&focus=`; the graph `graph_editor.js` in place of SvelteFlow; the replay
  `?execution=&workflow=` and the trial in `replay*.js`; the rules shared with the
  bot generated in `static/pages/dashboard/community/workflows/workflow_format/` by `scripts/workflow_from_shared.mjs`)
- `communication/`: `message_campaigns`, `regulation` (articles, arrival, access),
  `social_networks`
- `staff/`: `planning` (week, team, list, month), `staff_evaluations`,
  `staff_management` (members and their file, warnings, blacklist, polls,
  leadership, permissions, grades with their dialogs opened by address, the chart and its free canvas)
- `staff/tutoring`: the home, the path (`/tutoring/programs`, an objective edited in a
  window opened by `?item=`) and one tutoring (`/tutoring/{id}`)
- `staff/tickets`: performance, satisfaction, macros (editor opened by `?macro=`), blacklist, transcripts (reader
  opened by `?transcript=`), settings (section opened by `?section=`, the kinds edited in their window, the
  import from another bot), and the inbox (`?view=`, `?sort=`, `?q=`, `?ticket=`: the views, the search, the
  opened ticket with its conversation, its answer and the panel of who opened it; read again in place)
- `configuration/`: `ai_connection` (`/mcp-settings`: the keys, their sheet and direct link, the new key's form in a
  modal, the guide of each assistant, the widget, the logs `?logs=1`; values to copy in `components/data/copy_row.html`), `alert_settings`, `bot_identity` (`/custom-bot`: the profile and its preview, the own bot step by step, the domain; images taken by
  `components/forms/image_picker.html`), `bot_migration` (`/migration`: the bots found, the findings to tick, an export
  to import in `bot_migration.js`; the content read again in `components/onboarding/recovered_content.html`), `channel_health`, `channels_management`, `command_access`, `management_center`, `modules`, `public_pages`,
  `scheduled_tasks`, `server_backups`
- `integrations/`: `linked_channels`, `outgoing_webhooks`, `server_network`,
  `staff_servers`

A page is made of `src/pages/dashboard/<group>/<page>.rs` (the data, already
written in the member's language), `templates/pages/dashboard/<group>/<page>.html`,
and its styles and scripts, side by side in
`static/pages/dashboard/<group>/<page>/`. What the pages share is
in `src/pages/tools/` (texts, dates, figures, forms: nothing of a module), the bar at the
top, the menu and the visit of the member in `src/pages/dashboard_frame/`, and what only
a few pages read of another module in `src/pages/module_answers/`.
`birthdays` is the example of a page of settings: one form for each tab,
`data-guards`, and a `save_bar`.

## Scripts

- `static/shared/`: what several pages use, one folder for each theme: `navigation`,
  `forms`, `server`, `live`, `messages`, `dates`, `files`, `look`, `public`, `tracking`. `live/reload_later.js` (`data-reloads-in`) is only for a page that
  follows a task. `forms/declared_actions.js` sends what the HTML declares (`data-writes`,
  `data-confirms`, …); its header lists the attributes.
- Asking the server: `send` (`kotbo/send`) writes, `read` (`kotbo/read`) reads as JSON, a
  page, a part of one, a text or a file, and `readOrNull` when a page does without. No
  `fetch` by hand. `saveFile` (`kotbo/save-file`) gives the member a file.
- `static/pages/`: one folder for each page, where its template is in `templates/pages/`; `shared/` in a folder
  for what several of its pages use.
- `static/components/`: the styles and scripts of a component, where its template is in `templates/components/`.
- A module imports another by its name in `templates/includes/import_map.html`
  (`kotbo/send`), which carries its integrity hash.
- `{% static "…" %}` between single quotes for every script and style,
  `{% csp %}` on every script.
- `static/components/forms/dependent_fields.js`: a part of a form shown, and sent,
  only for some values of another field (`data-when`, `data-is`).
- `static/components/forms/ordered_rows.js`: rows put in order by dragging or with
  arrows, saved at each move (`data-order`, `data-shifts`).
- `data-changes-parts` (`live_parts.js`): a write that draws parts of the page
  again instead of reloading it; a dialog that carries it closes.
- `forms/{edits_bar,folded_guards,picked_members,ranged_number,role_tiers,text_list}`
  and `linked_user` (`data/user`) serve several pages: look there first.
- `static/components/forms/check_all.js` (`data-checks-all`), `forms/file_text.js` (a
  file read into a field) and `actions/copy.js` (`data-copies`).
- A name with a dot (`conditions.roleIds`) is sent nested; `data-item` makes an
  object of a list. `quests` is the example.
- A field's `id` never repeats the `name` of another field of its form:
  `form.elements[name]` would then return both.
- `forms/repeated_rows.js` numbers its rows (`data-numbered`), nests, and turns off
  the first and last move buttons (`data-ends`). `data-stays-sent` keeps the values
  of a hidden part in what is sent. `forms/shared_options.js` fills several selects
  from one list.
- A form shows its own state with `data-shown-edited`, `data-needs-edits`,
  `data-needs-saved` and `data-reverts`; `data-sends-form` on a button sends another
  form's values. `channels_management` is the example.
- A date alone is `data-instant` (what fills it) with `data-sent-at` (the time of the
  day it is sent as). `seasons` is the example.
- `data-if-changed` leaves out a field that still holds what the page was opened
  with; `data-moves` swaps a row of `repeated_rows.js` with its neighbour, and
  `<select data-swaps>` changes its kind in place.
- `<form data-live-errors>` with `forms/live_errors.js`: errors shown under the
  fields as they are written; a page's own rules go through `setCustomValidity`.
- `forms/emojis`: `emoji_field` and `emoji_adder` in the forms, one
  `emojis` by page outside them, fed by `shared/emojis.rs`. The
  catalogue `static/data/emojis/` is written by `scripts/emoji_catalog.ts`.
- An image from any site (Discord's own may keep it) is written without `crossorigin`, which would ask that
  site for a permission it rarely gives: `allow_outside_images` lets it in.
  `lotteries` is the example of both.
- Roles the bot will give go through `shared/assignable_roles.rs`: it says which ones
  Discord would refuse, and why.
- `forms/role_rights`, fed by `shared/role_rights.rs`: what each role may do in the
  section of a page (`RolePermissionSettings` in Svelte). `discord_logs` is the example.
- `forms/member_search` with `forms/member_search.js`: a member found by name, sent by id
  (`MemberSearchSelect` in Svelte). `tournaments` is the example.
- `<fieldset data-also-writes="PUT …">`: a part of a form with its own address, for one
  button over several addresses of the bot; `data-reasons` gives the texts of the codes
  a refusal answers; `data-says-if="result=disabled"` compares. `server_economy` is the
  example of the three.
- `forms/amount_range` (a slider over two number fields), `forms/duration_presets` (« = 6 h »
  and the usual durations), `forms/image_file` (an image sent as `data:image/…`) and
  `ordered_fields.js` (`data-at-least`: a number refused under another one).
- `data-least` and `data-most`: how many rows a list of `repeated_rows.js` keeps;
  `data-percent`: 30 sent as 0.3.
- `data-stays-shown`: a part that depends on another field is greyed instead of hidden.
- `economy/difficulties`: a level tried by the server first, then applied, for the prices and for
  the bestiary.
- An image kept as `data:` is written once in a page (`economy/currency`), then drawn
  with `<use>`.
- `data-unsent` keeps a field out of what a form sends. `data-closes-to` on a modal
  opens it with the page, and gives the address shown once it is closed.
- An entry of `actions/menu` may be a button: `writes`, `body`, `confirms`, `goes_to`,
  `opens` (a dialog) or `step` (read by the page's script).
- The pages of the dashboard open in the place of one another (`dashboard_frame/layout/in_place_pages.rs`
  lists them, `static/shared/navigation/show_part.js` shows them). A script stays there once its
  page is left: its selectors must only match its own page, `target.form === form()` must first
  check that there is a form, and its timers and listeners stop with the `signal` of `onPage`. The import
  map is read once: a `kotbo/…` module used by one of these pages goes in its unconditional part.
  `layouts/member.html` does the same for `/me`, `/servers`, `/wrapped` and the onboarding: what changes
  from one to the next is in its `page` block and, for what the scripts read on the body, in `page_said`.
  From one frame to the other, the browser loads the page.
- A part of a page drawn again by the server goes through `Visit::show_part`; its
  script calls `kotbo/styles` on what it receives, since `data-style` is not
  applied by itself. The studio of the tournaments is the example: Rust alone
  computes the schema and the preview.
- A list of channels repeated in many rows is written once, in a `<template>`:
  `event_routing.js` copies it before `search_select.js` reads it.
- A list of channels or roles goes through `form_choices::keeping`: without it, saving
  a form erases a choice that Discord no longer lists.
- `data-zone` on a form: its `data-instants` dates are read in that time zone, or in the
  one of its `timezone` field, through `kotbo/zoned-time` (`static/shared/dates/zoned_time.js`).
- `kotbo:write`, dispatched by a form before it is sent, lets a page's script send several
  writes (`detail.bodies`); `data-stopped` says how many went through when one is refused.
  `planning` is the example of the three.
- `forms/mode_switch` and `forms/step_slider` with `forms/simple_mode.js` (loaded before
  `dependent_fields.js`): the simple side of a form, whose sliders set several of its
  fields. `member_levels` is the example.
- `data-undo` on a button: the write waits 3 seconds, with a banner to cancel it
  (`kotbo/undo`, styles in `components/feedback/undo.css`, its button named by
  `data-undo-label` on the body).
- `kotbo:written`, sent before the page reloads after a write: a script that prevents it
  shows the change itself, from the answer in `detail.answer`. `planning` fetches its own address, then replaces `.plan`.
- `kotbo/live`: `followChanges(reasons, update)` listens to the bot's WebSocket and calls
  `update` when the server changes.
- `kotbo/markdown`: a text drawn as Discord shows it. `forms/markdown_field` is the field with its
  toolbar, templates and preview; `data-markdown` draws a text already written.
- A bubble over a page is the page itself, asked with `part=1`: Rust answers with
  `Visit::show_part` (`staff/planning_part.html`).
- `none` is a word of Tera: a parameter with that name always prints nothing. Use `empty`.

## Rules for templates

- No `style="…"`: the CSP refuses it. Write computed values in
  `data-style="…"`; `static/shared/look/computed_styles.js`, loaded by both layouts,
  applies them and ignores any property outside its list.
- `{{ body }}` is undefined in a component called without a body: write
  `{% if body %}{{ body }}{% endif %}`.
- A list argument is written `items={[…]}`. Put a map argument, or a list nested
  more than two deep, in a `{% set %}` first.
- An optional Rust field is passed as `{value or ""}` when the argument is typed
  `string`.
- One syntax error in any template stops the server from starting.

## Keep in Svelte/TS/JS

Keep the component in the browser when it owns behavior or state that Tera
cannot provide:

- Interactive editors, pickers, and builders: Markdown/image/color
  editors, and
  workflow/form/rule editors.
- Browser-managed state and context: Svelte stores/context, host shells,
  route/lazy-page state, and components that coordinate multiple children.
- User-triggered interactions: command palettes, keyboard shortcuts, menus,
  modal hosts, drag/drop, undo, unsaved-change prompts, and confirmation flows.
- Live or ephemeral UI: toast containers, notification polling, loading
  transitions, timers, animations, and story playback.
- Views whose source of truth is fetched or updated in the browser. Tera may
  render their initial/static representation, but the live component stays
  Svelte/TS/JS.

Examples to keep interactive include `DiscordMarkdownEditor`,
`EmojiPicker`, `ImagePicker`,
`AdminShell`, `ToastContainer`, `NotificationBell`,
and the onboarding step editors (`SiteEditor` and `WrappedExperience` are now
modules of their Tera pages, see above). `AdminShellHost`-style context
providers also remain client-side.

The boundary is the component's behavior, not its visual appearance: a visual
chart or notice can be Tera when Rust supplies the finished values; editing,
filtering, live updates, and browser-dependent calculations remain in
Svelte/TS/JS.
