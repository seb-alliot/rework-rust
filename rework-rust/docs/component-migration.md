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
- **Admin:** `admin/{badge,card,content_mix,dashboard_sketch,heatmap,stat}`
- **Aegis:** `aegis/{member_climate_card,scale}`
- **Analytics:** `analytics/{bar_list,chart_card,figures,kpi_tile,live_panel,metric_tabs,ring,rising_words,series_chart,share_bar,skeleton,sparkline,tag_joins_card,trend_chart}`
- **Announcements:** `announcements/preview`
- **Birthdays:** `birthdays/{extra_message,live_preview,preview,section_header,status_panel}`
- **Channels:** `channels_management/{by_channel,pinned_messages,counters,honeypot,access_requests,temp_voice,temp_voice_generators,open_temp_channels,auto_threads,thread_panels,unread}`
- **Data:** `data/{badge,booster_badge,emoji_text,icon,identity_card,list_row,metric_card,offer_card,server_header,server_tag,skeleton,stat,user}`
- **Dashboard:** `dashboard/{activity_card,figures_row,health_card,journal_table,log_field,member_card,menu_page,module_off,module_switch,notification,page_header,reason,score,server_icon,setup_card,sidebar,todo_list,todo_task,topbar,trader,update}` (page-specific components; sidebar/topbar behavior is supplied by their small JS modules)
- **Discord:** `discord/{button_message_preview,embed_preview,message_preview,scope}`; `discord/conversation` (a
  conversation the bot kept, from `shared/discord_conversation.rs`, read as Markdown by `conversation.js`)
- **Economy:** `economy/{black_market,currency,difficulties,items,pace_figures,players,reset,settings,shop,shop_forms}`
- **Game:** `rpg/{adventures,bestiary,dungeons,fields,fishing,guilds,monster_form,quests,raid,recipes,switch,titles}`, `rpg/tower/{clan,map_editor,overview,rewards,rules,shared,simulator,tower}`
- **Feedback:** `feedback/{callout,empty_state,inline_feedback,instance_blocked_banner,privacy_notice,reputation_announcement_preview,simple_mode_notice,discord_events_notice}`
- **Forms:** `forms/{amount_range,choice,choice_cards,duration_presets,field,file_groups,filter_select,image_file,macro_field,member_search,mode_switch,multi_select,native_choice,number_field,optional_color,options,role_rights,save_bar,searchable_select,select_field,settings_row,step_slider,text_field,toggle,usual_or_own}`
- **Giveaways:** `giveaways/preview` (static layout; trusted server-rendered content)
- **Layout/navigation:** `layout/{list_group,modal,section_card,settings_group}`; `navigation/{breadcrumbs,page_tabs}`
- **Login/staff:** `login/dashboard_sketch`; `staff/warn_meter`
- **Management centre:** `management/{access,channels,holder,member_file,move,overview,rights_form,search}`
- **Onboarding:** `onboarding/{discord_preview,kotbo_mark,quick_setup_hub}`
- **Planning:** `planning/{block,details,forms,poster,share,side,toolbar,views}`; scripts in
  `js/pages/dashboard/staff/planning/`: `planning` (draws again in place), `drag`, `bubble`, `forms`,
  `poster` (the month in an image), `share`
- **Public pages:** `public/preview` (dressed by `js/pages/dashboard/configuration/public_pages_preview.js`)
- **Logs:** `logs/automod_triggers`, `publication`, `structural_changes`
- **Lotteries:** `lotteries/card`, `form`, `form_rows`, `members`, `overview`, `sales`
- **Quests:** `quests/reward`
- **Sanctions:** `sanctions/selected_rule_chips`
- **Levels:** `member_levels/{announcements,gains,import,leaderboard,presets,progression}`
- **Seasons:** `seasons/announcement_preview`, `head`, `prize_rows`, `prizes`, `standings`
- **Clans:** `clans/{clan_list,clan_form,rebalance,seasons,points,bets,danger_zone}` (the tabs of `/clans`, one address each), with
  `js/pages/dashboard/leveling/clans/{clan_list,rebalance,seasons,points,bets}.js` (the task under way read again every five
  seconds; the plan of a rebalancing; the quick dates of a season; the points a level is worth and those given by hand;
  a debt cleared with or without what is still staked)
- **Welcome:** `welcome/{message,auto_roles,thread,thread_step,thread_page,experiments}` (the tabs of `/announcement`, also
  opened as `/welcome`; `message` is the arrival, the departure and the boost), with
  `js/pages/dashboard/communication/welcome_messages/{message_form,auto_roles,thread_forms,thread_menu_preview,experiments}.js`
  (a ready message and its preview; the three rules kept as the form says and the role of the tag written in the
  protection too; the sequence and the menu checked before they leave, the roles that replace one another; the menu as
  Discord shows it; the letters and shares of the versions of a test)
- **Site:** `site/{funnel_card,icon,template_thumb}` (`template_thumb` takes server-resolved theme tokens and section silhouettes)
- **Staff:** `staff/{grade_chip,hierarchy_icon,staff_avatar}`; those of `/staff-management`:
  `staff/{activity,blacklist,directory,member_file,member_forms,org_chart,polls,roles,roles_forms,warnings,write_forms}`, with
  `js/pages/dashboard/staff/{staff_directory,member_dialogs,roles_tab,org_chart,org_canvas}.js` (the views of the directory, kept in
  `localStorage`; the member a dialog is opened for; a grade moved by its handle, the live preview of a pole; the chart's
  type, layout, edit mode and exports; the free canvas). Shared: `kotbo/staff-moves` (`staff_moves.js`, how a grade, a pole
  or a member is moved) and `kotbo/xlsx` (`shared/xlsx_file.js`, a one-sheet `.xlsx` written without a library)
- **Integrations:** `integrations/linked_server`; **campaigns:** `campaigns/step`
- **Rules:** `regulation/{arrival,articles,captcha,identity,publication}`
- **Forms:** `custom_forms/{builder_question,builder_tools,card,form_preview,panels,response_list,statistics}`; **alerts:** `alerts/switch`
- **Reputation:** `reputation/{adjustment,history,overview,settings,tiers}`
- **Starboard:** `starboard/{card,entries,message_preview,overview,settings}`
- **Suggestions:** `suggestions/*`, with `message_preview`
- **Nicknames:** `nickname_moderation/{checks,exceptions,words}`
- **Tickets:** `tickets/recording_notice_preview`; those of `/tickets`: `tickets/{inbox,performance,reviews,macros,blacklist,transcripts,settings}`
  (`reviews` is also the whole of `/ticket-reviews`), with `js/pages/dashboard/staff/tickets/{inbox,search_list,ban_form,macros,transcripts,ticket_settings,ticket_import}.js`
- **Tutoring:** `tutoring/{card,home,programs,period}`, with `js/pages/dashboard/staff/tutoring.js`
- **Tournaments:** `tournaments/{champion,draw,entrant_label,final_standings,match_card,mini_graph,progress_bar,standings}`;
  the board: `{board,board_card,board_tab,cards,entrant,lobby_card,rounds,table,tree}` (`board.js` lights up an
  entrant and turns the rounds on a phone); the sheet: `{duel_sides,entrant_dialogs,entrants,hand_layout,history,match_form,sheet,start_form,to_play,write}`;
  the studio: `{branch,choice,details,format,format_picker,phase_editor,schema,setting,studio}`
- **Triggers/workflows:** `triggers/{invite_notice,reputation_notice}`; `workflows/step_message_preview`
- **Wrapped:** `wrapped/{emoji,fill,foot,global_slide,hero,lead,logo,rank,ring,stack,sticker}` (sticker outline is precomputed)

Some templates are reusable presentation building blocks rather than a strict
one-file-to-one-Svelte mapping. Several require preformatted values or
precomputed SVG/graph coordinates by design.

## Pages of the dashboard

Written in Tera under `/dashboard/{guild_id}`, 47 with the home. `IN_TERA`
(`src/pages/dashboard/shared/page_links.rs`) lists their addresses; every other
link opens the Svelte page.

The files are grouped as in the menu, with the same folder and the same name in
Rust, in the templates, in the styles and in the scripts:

- `general/`: `home`, `kotbo_updates`, `notifications`, `server_analytics` (`/analytics/{view}`: every view of `sections.rs` drawn by the server from `?period=&from=&to=&compare=&channel=&role=&type=&tag=&tenure=&nostaff=&bots=`; alerts and reports in `automation.rs`, each rule in its own dialog; the saved views as links in `saved_views.rs`; the export written in the browser by `components/analytics/export.js` from the addresses of `export.rs`; the search Ctrl J and its small report in `components/analytics/questions/`), `server_pulse`,
  `server_setup`, `ticket_reviews`
- `moderation/`: `activity_log`, `custom_forms` (with the builder of a form, its
  responses, their statistics and their file), `discord_logs`, `invitations` (`/invitations/{,sources,top,suspensions}`:
  the links filtered and sorted by the server (`?q=&status=&sort=&order=`), a provenance named in place by `?source=`;
  the sheet of a link `?invite=` (or the old `/invitations/{code}`) with its views `?view=` over `?days=`,
  the invited filtered by `?jq=&jstatus=&jsort=&jpage=`; copying and the CSV/XLSX exports in `invitations.js`),
  `member_list`, `message_search`, `server_events`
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
  bot generated in `static/js/shared/workflow/` by `scripts/workflow_from_shared.mjs`)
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
`static/css/pages/dashboard/<group>/<page>.css` and, if it needs one, a script in
`static/js/pages/dashboard/<group>/`. What several pages use is in
`src/pages/dashboard/shared/`; the bar at the top and the menu are in `layout/`.
`birthdays` is the example of a page of settings: one form for each tab,
`data-guards`, and a `save_bar`.

## Scripts

- `static/js/shared/`: on every page, but `reload_later.js` (`data-reloads-in`, for
  a page that follows a task). `declared_actions.js` sends what the HTML declares
  (`data-writes`, `data-confirms`, …); its header lists the attributes.
- `static/js/pages/`: one page only.
- `static/components/**/*.js`: next to the styles of their component.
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
- A part of a page drawn again by the server goes through `Visit::show_part`; its
  script calls `kotbo/styles` on what it receives, since `data-style` is not
  applied by itself. The studio of the tournaments is the example: Rust alone
  computes the schema and the preview.
- A list of channels repeated in many rows is written once, in a `<template>`:
  `event_routing.js` copies it before `search_select.js` reads it.
- A list of channels or roles goes through `form_choices::keeping`: without it, saving
  a form erases a choice that Discord no longer lists.
- `data-zone` on a form: its `data-instants` dates are read in that time zone, or in the
  one of its `timezone` field, through `kotbo/zoned-time` (`static/js/shared/zoned_time.js`).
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
  `data-style="…"`; `static/js/shared/computed_styles.js`, loaded by both layouts,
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

Examples to keep interactive include `CommandPalette`, `DiscordMarkdownEditor`,
`EmojiPicker`, `ImagePicker`,
`AdminShell`, `ToastContainer`, `NotificationBell`, `WrappedExperience`,
`SiteEditor`, and the onboarding step editors. `AdminShellHost`-style context
providers also remain client-side.

The boundary is the component's behavior, not its visual appearance: a visual
chart or notice can be Tera when Rust supplies the finished values; editing,
filtering, live updates, and browser-dependent calculations remain in
Svelte/TS/JS.
