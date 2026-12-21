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
- **Analytics:** `analytics/{bar_list,figures,kpi_tile,metric_tabs,ring,rising_words,series_chart,share_bar,skeleton,sparkline,tag_joins_card,trend_chart}`
- **Announcements:** `announcements/preview`
- **Birthdays:** `birthdays/{extra_message,live_preview,preview,section_header,status_panel}`
- **Data:** `data/{badge,booster_badge,emoji_text,icon,identity_card,list_row,metric_card,offer_card,server_header,server_tag,skeleton,stat,user}`
- **Dashboard:** `dashboard/{activity_card,figures_row,health_card,log_field,member_card,menu_page,module_off,notification,page_header,reason,score,server_icon,setup_card,sidebar,todo_list,todo_task,topbar,trader,update}` (page-specific components; sidebar/topbar behavior is supplied by their small JS modules)
- **Discord:** `discord/{button_message_preview,embed_preview,message_preview,scope}`
- **Feedback:** `feedback/{callout,empty_state,inline_feedback,instance_blocked_banner,privacy_notice,reputation_announcement_preview,simple_mode_notice,discord_events_notice}`
- **Forms:** `forms/{choice,field,file_groups,filter_select,macro_field,multi_select,native_choice,optional_color,save_bar,searchable_select,select_field,settings_row,text_field,toggle,usual_or_own}`
- **Giveaways:** `giveaways/preview` (static layout; trusted server-rendered content)
- **Layout/navigation:** `layout/{list_group,modal,section_card,settings_group}`; `navigation/{breadcrumbs,page_tabs}`
- **Login/staff:** `login/dashboard_sketch`; `staff/warn_meter`
- **Onboarding:** `onboarding/{discord_preview,kotbo_mark,quick_setup_hub}`
- **Public pages:** `public/preview` (dressed by `js/pages/public_preview.js`)
- **Quests:** `quests/reward`
- **Sanctions:** `sanctions/selected_rule_chips`
- **Seasons:** `seasons/announcement_preview`
- **Site:** `site/{funnel_card,icon,template_thumb}` (`template_thumb` takes server-resolved theme tokens and section silhouettes)
- **Staff:** `staff/{grade_chip,hierarchy_icon,staff_avatar}`
- **Community previews:** `starboard/message_preview`, `suggestions/message_preview`, `tickets/recording_notice_preview`
- **Tournaments:** `tournaments/{champion,draw,entrant_label,final_standings,match_card,mini_graph,progress_bar,standings}` (`match_card` is read-only; client-side match editing/highlighting remains Svelte)
- **Triggers/workflows:** `triggers/{invite_notice,reputation_notice}`; `workflows/step_message_preview`
- **Wrapped:** `wrapped/{emoji,fill,foot,global_slide,hero,lead,logo,rank,ring,stack,sticker}` (sticker outline is precomputed)

Some templates are reusable presentation building blocks rather than a strict
one-file-to-one-Svelte mapping. Several require preformatted values or
precomputed SVG/graph coordinates by design.

## Pages of the dashboard

Written in Tera under `/dashboard/{guild_id}`: the home, `activity`, `birthdays`,
`evaluations`, `events`, `marketplace`, `members`, `network`, `notifications`,
`public-pages`, `pulse`, `quests`, `schedules`, `security/filters/servers`,
`setup`, `social-networks`, `ticket-reviews` and `updates`. `IN_TERA`
(`src/pages/dashboard/mod.rs`) lists them; every other link opens the Svelte page.

A page is made of `src/pages/dashboard/<page>.rs` (the data, already written in the
member's language), `templates/pages/dashboard/<page>.html`, its styles in
`static/css/pages/` and, if it needs one, a script in `static/js/pages/`.
`birthdays` is the example of a page of settings: one form for each tab,
`data-guards`, and a `save_bar`.

## Scripts

- `static/js/shared/`: on every page. `actions.js` sends what the HTML declares
  (`data-writes`, `data-confirms`, …); its header lists the attributes.
- `static/js/pages/`: one page only.
- `static/components/**/*.js`: next to the styles of their component.
- A module imports another by its name in `templates/includes/import_map.html`
  (`kotbo/send`), which carries its integrity hash.
- `{% static "…" %}` between single quotes for every script and style,
  `{% csp %}` on every script.
- `static/components/forms/dependent_fields.js`: a part of a form shown, and sent,
  only for some values of another field (`data-when`, `data-is`).
- A name with a dot (`conditions.roleIds`) is sent nested; `data-item` makes an
  object of a list. `quests` is the example.
- A field's `id` never repeats the `name` of another field of its form:
  `form.elements[name]` would then return both.
- A list of channels or roles goes through `pickers::keeping`: without it, saving
  a form erases a choice that Discord no longer lists.

## Rules for templates

- No `style="…"`: the CSP refuses it. Write computed values in
  `data-style="…"`; `static/js/shared/computed_styles.js`, loaded by both layouts,
  applies them and ignores any property outside its list.
- Images from another site need `crossorigin="anonymous"`. The Svelte pages
  don't set it: `src/frontend/outside_images.rs` lets theirs through.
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

- Interactive editors, pickers, and builders: Markdown/emoji/image/color
  editors, member lookup, range sliders, tournament preset selection, and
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
`EmojiPicker`, `ImagePicker`, `AmountRangeSlider`, `MemberSearchSelect`,
`AdminShell`, `ToastContainer`, `NotificationBell`, `WrappedExperience`,
`SiteEditor`, and the onboarding step editors. `AdminShellHost`-style context
providers also remain client-side.

The boundary is the component's behavior, not its visual appearance: a visual
chart or notice can be Tera when Rust supplies the finished values; editing,
filtering, live updates, and browser-dependent calculations remain in
Svelte/TS/JS.
