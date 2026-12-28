//! What the page shows of the tab opened.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    DAYS_AHEAD, MODULE, PART, PATH, TEMPLATE, Tab,
    announcement::{Announcement, Rewards, hour_name},
    bot_answers::{Answer, Settings},
    overview::{Celebrated, Overview, chart_of, name_of},
    page_texts::TEXTS,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_birthdays::{self, formulaires::BirthdaySettings};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    forms::form_choices::{Choice, with_missing_choices},
    page::{page_links::link_to, side_status::StatusRow},
    writing::translated_texts::{
        Texts, number, percent, text, text_with, texts, without_custom_emoji,
    },
};

/// What `pages/dashboard/community/birthdays.html` shows.
#[derive(Serialize)]
struct BirthdaysPage {
    /// Where the forms go.
    address: String,
    is_off: bool,
    module: PageModule,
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
struct MembersTab {
    channels: Vec<Choice>,
    calendar: String,
}

/// The tab `asked` of the page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &str,
) -> Result<Response, Failure> {
    let Some(tab) = Tab::named(asked) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (shell, answer, channels, roles) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(guild_birthdays::read(visit.engine(), visit.member.clone())),
        server_choices::writable_channels(visit),
        server_choices::roles(visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = BirthdaysPage {
        address: link_to(id, PATH),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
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
                server: &state.guild_name,
                member: &visit.member.session.username,
            };
            let may_manage =
                visit.member.access.can_manage_settings() || state.may_configure(MODULE);
            known.content(answer, tab, may_manage)
        }),
        text: texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "birthdays",
        &page,
    ))
}

/// What Discord says of the server; `None` when it doesn't answer.
struct Known<'a> {
    channels: Option<Vec<Choice>>,
    roles: Option<Vec<Choice>>,
    guild_id: &'a str,
    /// Whom the example of an announcement celebrates, and where.
    server: &'a str,
    member: &'a str,
}

impl Known<'_> {
    fn content(self, answer: Answer, tab: Tab, may_manage: bool) -> Content {
        let settings = answer.config;
        let status = self.status(&settings, answer.total);
        let Self {
            channels,
            roles,
            guild_id,
            server,
            member,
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
                    signups: chart_of(answer.stats.signups),
                    announcement: link(Tab::Announcement),
                    rewards: link(Tab::Rewards),
                    members: link(Tab::Members),
                });
            }
            Tab::Announcement => {
                content.announcement = Some(Announcement::of(
                    &content.settings,
                    with_missing_choices(channels, &[&content.settings.channel_id], &gone_channel),
                    server,
                    member,
                ));
            }
            Tab::Rewards => {
                content.rewards = Some(Rewards {
                    roles: with_missing_choices(
                        roles.unwrap_or_default(),
                        &[&content.settings.role_id, &content.settings.gift_role_id],
                        &gone_role,
                    ),
                    items: with_missing_choices(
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
                    largest_gift: BirthdaySettings::MOST_GIVEN,
                    largest_boost: BirthdaySettings::MOST_BOOST,
                    boost_hint: text_with(
                        "bdy_gift_xp_boost_hint",
                        &[("max", &BirthdaySettings::MOST_BOOST.to_string())],
                    ),
                });
            }
            Tab::Members => {
                content.members = Some(MembersTab {
                    channels: with_missing_choices(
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
