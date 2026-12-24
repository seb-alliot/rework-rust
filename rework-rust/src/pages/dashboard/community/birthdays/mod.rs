//! `/dashboard/{guild_id}/birthdays`: who is celebrated soon, and how the bot
//! does it. Each tab saves its own settings.
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use crate::common::response::Failure;
use crate::formulaires::birthdays::extra_message_field;
use crate::guild::birthdays as guild_birthdays;
use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        charts::{Chart, Kind, Plot, Series},
        form_choices::{self, Choice, keeping},
        htmx_forms::is_from_htmx,
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::read_answer,
        side_status::StatusRow,
        translated_texts::{
            Texts, decimal, number, percent, short_day, text, text_with, texts,
            without_custom_emoji,
        },
    },
};

pub use writes::{create_role, new_message, post_panel, save, try_announcement};

const TEMPLATE: &str = "pages/dashboard/community/birthdays.html";
/// What the tabs and the forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_birthdays_content.html";
const PATH: &str = "/birthdays";
const MODULE: &str = "birthdays";

/// The limits of the bot (`packages/shared/src/birthdays/config.ts`).
const LONGEST_MESSAGE: u32 = 1000;
const MOST_EXTRA_MESSAGES: u32 = 10;
const LARGEST_GIFT: u32 = 100_000;
const DAYS_AHEAD: &str = "30";
/// What the bot colors the calendar with, until the server picks a color.
const USUAL_COLOR: &str = "#F47FFF";

const TEXTS: &[&str] = &[
    "bdy_advice_no_channel_action",
    "bdy_advice_no_channel_desc",
    "bdy_advice_no_channel_title",
    "bdy_advice_no_members_action",
    "bdy_advice_no_members_desc",
    "bdy_advice_no_members_title",
    "bdy_advice_role_action",
    "bdy_calendar_channel_label",
    "bdy_calendar_hint",
    "bdy_calendar_label",
    "bdy_calendar_none",
    "bdy_calendar_preview_alt",
    "bdy_calendar_preview_button",
    "bdy_calendar_preview_hint",
    "bdy_channel_hint",
    "bdy_channel_label",
    "bdy_channel_none",
    "bdy_channel_placeholder",
    "bdy_default_group",
    "bdy_default_message",
    "bdy_dm_hint",
    "bdy_dm_label",
    "bdy_dm_message_label",
    "bdy_embed_color_label",
    "bdy_embed_hint",
    "bdy_embed_label",
    "bdy_extra_add",
    "bdy_extra_label",
    "bdy_extra_remove",
    "bdy_gift_coins_hint",
    "bdy_gift_coins_label",
    "bdy_gift_item_hint",
    "bdy_gift_item_label",
    "bdy_gift_item_none",
    "bdy_gift_role_hint",
    "bdy_gift_role_label",
    "bdy_gift_xp_hint",
    "bdy_gift_xp_label",
    "bdy_group_hint",
    "bdy_group_label",
    "bdy_hour_hint",
    "bdy_hour_label",
    "bdy_how_body",
    "bdy_how_title",
    "bdy_image_hint",
    "bdy_image_label",
    "bdy_load_error",
    "bdy_member_gifts_hint",
    "bdy_member_gifts_label",
    "bdy_message_label",
    "bdy_message_placeholder",
    "bdy_page_desc",
    "bdy_page_title",
    "bdy_panel_channel_label",
    "bdy_panel_desc",
    "bdy_panel_heading",
    "bdy_panel_post",
    "bdy_panel_text_hint",
    "bdy_panel_text_label",
    "bdy_preview_group_toggle",
    "bdy_preview_heading",
    "bdy_preview_variants",
    "bdy_reminder_channel_label",
    "bdy_reminder_hint",
    "bdy_reminder_label",
    "bdy_reminder_none",
    "bdy_role_create",
    "bdy_role_create_hint",
    "bdy_role_hint",
    "bdy_role_label",
    "bdy_role_none",
    "bdy_role_unmanageable_body",
    "bdy_role_unmanageable_title",
    "bdy_section_dm_desc",
    "bdy_section_dm_title",
    "bdy_section_gift_desc",
    "bdy_section_gift_title",
    "bdy_section_messages_desc",
    "bdy_section_messages_title",
    "bdy_section_preview_desc",
    "bdy_section_style_desc",
    "bdy_section_style_title",
    "bdy_section_when_desc",
    "bdy_section_when_title",
    "bdy_stat_registered",
    "bdy_stat_share",
    "bdy_stat_signups",
    "bdy_stat_visible",
    "bdy_status_title",
    "bdy_tabs_label",
    "bdy_test_hint",
    "bdy_test_send",
    "bdy_upcoming_empty_desc",
    "bdy_upcoming_empty_title",
    "bdy_wish_button_preview",
    "bdy_wish_hint",
    "bdy_wish_label",
    "common_reason_no_permission",
    "common_save",
    "mp_module_off_title",
    "nav_modules",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Announcement,
    Rewards,
    Members,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 4] = [
        (Self::Overview, "", "bdy_tab_overview", "gift"),
        (
            Self::Announcement,
            "announcement",
            "bdy_tab_announcement",
            "megaphone",
        ),
        (Self::Rewards, "rewards", "bdy_tab_rewards", "award"),
        (Self::Members, "members", "bdy_tab_members", "calendar"),
    ];

    fn named(name: &str) -> Option<Self> {
        let known = Self::ALL.into_iter().find(|(_, each, ..)| *each == name);
        known.map(|(tab, ..)| tab)
    }

    fn path(self) -> String {
        let (_, name, ..) = Self::ALL[self as usize];
        if name.is_empty() {
            PATH.to_string()
        } else {
            format!("{PATH}/{name}")
        }
    }
}

#[derive(Deserialize)]
pub struct Asked {
    tab: Option<String>,
}

/// `/birthdays`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Settings,
    /// `None` without a role, or when the bot can't tell.
    role_manageable: Option<bool>,
    total: i64,
    member_count: Option<i64>,
    stats: Stats,
    upcoming: Vec<Upcoming>,
    gift_items: Vec<GiftItem>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Settings {
    channel_id: Option<String>,
    role_id: Option<String>,
    message: Option<String>,
    extra_messages: Vec<String>,
    group_message: Option<String>,
    announce_hour: u32,
    embed_enabled: bool,
    embed_color: Option<String>,
    image_url: Option<String>,
    wish_button: bool,
    dm_enabled: bool,
    dm_message: Option<String>,
    reminder_channel_id: Option<String>,
    calendar_channel_id: Option<String>,
    gift_coins: i64,
    gift_xp: i64,
    gift_role_id: Option<String>,
    gift_item_id: Option<String>,
    member_gifts: bool,
}

#[derive(Deserialize)]
struct Stats {
    signups: Vec<Signups>,
    visible: i64,
}

#[derive(Deserialize)]
struct Signups {
    /// `2026-12`.
    month: String,
    count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Upcoming {
    user_id: String,
    day: u32,
    month: u32,
    in_days: i64,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct GiftItem {
    id: String,
    name: String,
    emoji: Option<String>,
}

/// What `pages/dashboard/community/birthdays.html` shows.
#[derive(Serialize)]
struct BirthdaysPage {
    /// Where the forms go.
    address: String,
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// `None` when it can't be read.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    status: Vec<StatusRow>,
    may_manage: bool,
    role_is_out_of_reach: bool,
    settings: Settings,
    /// One of them, the tab's.
    overview: Option<Overview>,
    announcement: Option<Announcement>,
    rewards: Option<Rewards>,
    members: Option<MembersTab>,
}

#[derive(Serialize)]
struct Overview {
    registered: String,
    share: String,
    visible: String,
    has_members: bool,
    upcoming_title: String,
    total: String,
    upcoming: Vec<Celebrated>,
    signups: Chart,
    announcement: String,
    rewards: String,
    members: String,
}

#[derive(Serialize)]
struct Celebrated {
    name: String,
    avatar_url: Option<String>,
    date: String,
    when: String,
    is_today: bool,
}

#[derive(Serialize)]
struct Announcement {
    channels: Vec<Choice>,
    hours: Vec<Hour>,
    color: String,
    longest: u32,
    most_extras: u32,
    /// The messages drawn along with the main one, each with a field of its own.
    extras: Vec<ExtraMessage>,
    message_hint: String,
    extra_hint: String,
    dm_hint: String,
    dm_placeholder: String,
    /// What can be put in a message.
    member_marks: Vec<Mark>,
    group_marks: Vec<Mark>,
    example: Example,
}

#[derive(Serialize)]
struct ExtraMessage {
    field: String,
    value: String,
}

#[derive(Serialize)]
struct Hour {
    value: u32,
    label: String,
}

/// A word replaced in a message, as `components/forms/macro_field.html` takes it.
#[derive(Serialize)]
struct Mark {
    token: &'static str,
    label: String,
}

/// Whom the preview celebrates.
#[derive(Serialize)]
struct Example {
    name: String,
    server: String,
    users: String,
}

#[derive(Serialize)]
struct Rewards {
    roles: Vec<Choice>,
    items: Vec<Choice>,
    largest_gift: u32,
}

#[derive(Serialize)]
struct MembersTab {
    channels: Vec<Choice>,
    calendar: String,
}

pub async fn birthdays(
    Extension(engine): Extension<AEngine>,
    asked: Result<Path<Asked>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = asked.ok().and_then(|Path(Asked { tab })| tab);
    show(&engine, &visit, request, &asked.unwrap_or_default()).await
}

/// The tab `asked` of the page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &str,
) -> Result<Response, Failure> {
    let Some(tab) = Tab::named(asked) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, answer, channels, roles) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(guild_birthdays::read(visit.engine(), visit.member.clone())),
        form_choices::writable_channels(visit),
        form_choices::roles(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = BirthdaysPage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Tab::ALL
            .into_iter()
            .map(|(each, _, label, icon)| PageTab {
                label: text(label),
                icon,
                href: link_to(id, &each.path()),
                active: each == tab,
            })
            .collect(),
        content: answer.map(|answer| {
            let known = Known {
                channels,
                roles,
                guild_id: id,
            };
            let may_manage =
                visit.member.access.can_manage_settings() || state.may_configure(MODULE);
            known.content(answer, tab, &shell, may_manage)
        }),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "birthdays", &page))
}

/// What Discord says of the server; `None` when it doesn't answer.
struct Known<'a> {
    channels: Option<Vec<Choice>>,
    roles: Option<Vec<Choice>>,
    guild_id: &'a str,
}

impl Known<'_> {
    fn content(self, answer: Answer, tab: Tab, shell: &Shell, may_manage: bool) -> Content {
        let settings = answer.config;
        let status = self.status(&settings, answer.total);
        let Self {
            channels,
            roles,
            guild_id,
        } = self;
        // Without Discord's answer, nothing says that they are gone.
        let gone = |label: &str, choices: &Option<Vec<Choice>>| match choices {
            Some(_) => text(label),
            None => String::new(),
        };
        let gone_channel = gone("bdy_channel_gone", &channels);
        let gone_role = gone("bdy_role_gone", &roles);
        let channels = channels.unwrap_or_default();
        let link = |tab: Tab| link_to(guild_id, &tab.path());
        let mut content = Content {
            status,
            may_manage,
            role_is_out_of_reach: answer.role_manageable == Some(false),
            overview: None,
            announcement: None,
            rewards: None,
            members: None,
            settings,
        };
        match tab {
            Tab::Overview => {
                content.overview = Some(Overview {
                    registered: number(answer.total),
                    share: answer.member_count.filter(|count| *count > 0).map_or_else(
                        || "-".to_string(),
                        |count| percent(answer.total as f64 / count as f64 * 100.0, 0),
                    ),
                    visible: number(answer.stats.visible),
                    has_members: answer.total > 0,
                    upcoming_title: text_with("bdy_upcoming_heading", &[("days", DAYS_AHEAD)]),
                    total: text_with("bdy_total", &[("count", &number(answer.total))]),
                    upcoming: answer.upcoming.into_iter().map(Celebrated::of).collect(),
                    signups: chart_of(&answer.stats.signups),
                    announcement: link(Tab::Announcement),
                    rewards: link(Tab::Rewards),
                    members: link(Tab::Members),
                });
            }
            Tab::Announcement => {
                content.announcement = Some(Announcement::of(
                    &content.settings,
                    keeping(channels, &[&content.settings.channel_id], &gone_channel),
                    shell,
                ));
            }
            Tab::Rewards => {
                content.rewards = Some(Rewards {
                    roles: keeping(
                        roles.unwrap_or_default(),
                        &[&content.settings.role_id, &content.settings.gift_role_id],
                        &gone_role,
                    ),
                    items: keeping(
                        answer
                            .gift_items
                            .into_iter()
                            .map(|item| {
                                let emoji =
                                    without_custom_emoji(item.emoji.as_deref().unwrap_or_default());
                                Choice {
                                    name: format!("{emoji} {}", item.name).trim().to_string(),
                                    id: item.id,
                                }
                            })
                            .collect(),
                        &[&content.settings.gift_item_id],
                        "",
                    ),
                    largest_gift: LARGEST_GIFT,
                });
            }
            Tab::Members => {
                content.members = Some(MembersTab {
                    channels: keeping(
                        channels,
                        &[
                            &content.settings.calendar_channel_id,
                            &content.settings.reminder_channel_id,
                        ],
                        &gone_channel,
                    ),
                    calendar: format!("/api/dashboard/guilds/{guild_id}/birthdays/calendar.png"),
                });
            }
        }
        content
    }

    /// What is saved, thus what runs on Discord.
    fn status(&self, settings: &Settings, total: i64) -> Vec<StatusRow> {
        let row = |label: &str, value: String| StatusRow {
            label: text(label),
            value,
            muted: false,
            divider: false,
        };
        let named =
            |label: &str, id: &Option<String>, choices: &Option<Vec<Choice>>, none, gone| {
                StatusRow {
                    muted: id.is_none(),
                    ..row(
                        label,
                        name_of(id.as_deref(), choices.as_deref(), none, gone),
                    )
                }
            };
        let channel =
            |label: &str, id, none| named(label, id, &self.channels, none, "bdy_channel_gone");
        let on_or_off = |is_on| {
            text(if is_on {
                "bdy_status_on"
            } else {
                "bdy_status_off"
            })
        };
        vec![
            channel(
                "bdy_channel_label",
                &settings.channel_id,
                "bdy_channel_none",
            ),
            row("bdy_hour_label", hour_name(settings.announce_hour)),
            named(
                "bdy_role_label",
                &settings.role_id,
                &self.roles,
                "bdy_role_none",
                "bdy_role_gone",
            ),
            row("bdy_status_gift", settings.gift()),
            row("bdy_wish_label", on_or_off(settings.wish_button)),
            row("bdy_section_dm_title", on_or_off(settings.dm_enabled)),
            StatusRow {
                divider: true,
                ..channel(
                    "bdy_calendar_label",
                    &settings.calendar_channel_id,
                    "bdy_calendar_none",
                )
            },
            channel(
                "bdy_reminder_label",
                &settings.reminder_channel_id,
                "bdy_reminder_none",
            ),
            StatusRow {
                divider: true,
                ..row("bdy_stat_registered", number(total))
            },
        ]
    }
}

/// The name of the choice `id`; `gone` when Discord no longer has it, `id`
/// itself when Discord doesn't answer.
fn name_of(id: Option<&str>, choices: Option<&[Choice]>, none: &str, gone: &str) -> String {
    match (id, choices) {
        (None, _) => text(none),
        (Some(id), None) => id.to_string(),
        (Some(id), Some(choices)) => choices
            .iter()
            .find(|choice| choice.id == id)
            .map_or_else(|| text(gone), |choice| choice.name.clone()),
    }
}

impl Settings {
    fn gift(&self) -> String {
        if self.gift_coins == 0 && self.gift_xp == 0 {
            return text("bdy_gift_none");
        }
        text_with(
            "bdy_gift_summary",
            &[
                ("coins", &number(self.gift_coins)),
                ("xp", &number(self.gift_xp)),
            ],
        )
    }
}

impl Celebrated {
    fn of(upcoming: Upcoming) -> Self {
        // A leap year: February 29 is a birthday too.
        let date = format!("2000-{:02}-{:02}", upcoming.month, upcoming.day);
        Self {
            name: upcoming.display_name.unwrap_or(upcoming.user_id),
            avatar_url: upcoming.avatar_url,
            date: short_day(&date),
            when: match upcoming.in_days {
                0 => text("bdy_today"),
                days => text_with("bdy_in_days", &[("days", &days.to_string())]),
            },
            is_today: upcoming.in_days == 0,
        }
    }
}

fn chart_of(signups: &[Signups]) -> Chart {
    Plot {
        color: "var(--series-1)",
        // `12/2026`.
        names: signups
            .iter()
            .map(|signups| match signups.month.split_once('-') {
                Some((year, month)) => format!("{month}/{year}"),
                None => signups.month.clone(),
            })
            .collect(),
        series: vec![Series {
            label: text("bdy_stat_signups"),
            kind: Kind::Main,
            values: signups.iter().map(|signups| Some(signups.count)).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| decimal(value, 0),
    }
    .draw()
}

fn hour_name(hour: u32) -> String {
    format!("{hour:02}:00")
}

fn mark(token: &'static str, label: &str) -> Mark {
    Mark {
        token,
        label: text(label),
    }
}

/// What can be put in a message to one member.
fn member_marks() -> Vec<Mark> {
    vec![
        mark("{user}", "bdy_var_user"),
        mark("{nom}", "bdy_var_name"),
        mark("{serveur}", "bdy_var_server"),
    ]
}

impl Announcement {
    fn of(settings: &Settings, channels: Vec<Choice>, shell: &Shell) -> Self {
        let longest = LONGEST_MESSAGE.to_string();
        let most_extras = MOST_EXTRA_MESSAGES.to_string();
        let server = shell.server_name();
        let name = shell.member_name();
        Self {
            channels,
            hours: (0..24)
                .map(|hour| Hour {
                    value: hour,
                    label: hour_name(hour),
                })
                .collect(),
            color: settings
                .embed_color
                .clone()
                .unwrap_or_else(|| USUAL_COLOR.to_string()),
            longest: LONGEST_MESSAGE,
            most_extras: MOST_EXTRA_MESSAGES,
            extras: settings
                .extra_messages
                .iter()
                .enumerate()
                .map(|(at, message)| ExtraMessage {
                    field: extra_message_field(at),
                    value: message.clone(),
                })
                .collect(),
            message_hint: text_with("bdy_message_hint", &[("max", &longest)]),
            extra_hint: text_with("bdy_extra_hint", &[("max", &most_extras)]),
            dm_hint: text_with("bdy_dm_message_hint", &[("max", &longest)]),
            dm_placeholder: text_with("bdy_dm_message_placeholder", &[("server", server)]),
            member_marks: member_marks(),
            group_marks: vec![
                mark("{users}", "bdy_var_users"),
                mark("{serveur}", "bdy_var_server"),
            ],
            example: Example {
                users: text_with("bdy_preview_users", &[("user", &format!("@{name}"))]),
                name: name.to_string(),
                server: server.to_string(),
            },
        }
    }
}
