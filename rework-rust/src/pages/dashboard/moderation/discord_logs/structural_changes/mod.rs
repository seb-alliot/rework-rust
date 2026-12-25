//! Each change of a member, a role, a channel or a message, with its state before
//! and after.
mod asked;
mod events;

use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use asked::{Asked, Filters};
use base::common::{database::db::now, web::response::Failure};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use entities_measures::audit_logger_config;
use events::{EventRow, Executors, Found};
use guild_discord_logs::{formulaires::ChangeRecording, structural_changes};
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::with_missing_choices,
    writing::translated_texts::{number, text_with},
};

const BY_PAGE: i64 = 25;

#[derive(Serialize)]
pub struct StructuralChanges {
    is_paused: bool,
    /// For who may change them.
    settings: Option<Settings>,
    filters: Filters,
    total: String,
    events: Vec<EventRow>,
    pages: String,
    previous: Option<String>,
    next: Option<String>,
}

#[derive(Serialize)]
struct Settings {
    form: ChangeRecording,
    /// The page as it is filtered, which the answer shows again.
    action: String,
    /// Refused, it stays open.
    is_open: bool,
}

impl StructuralChanges {
    /// `sent`: the settings, when they were refused.
    pub async fn ask(
        visit: &Visit,
        request: &Page,
        zone: &Tz,
        may_manage: bool,
        sent: Option<ChangeRecording>,
    ) -> Result<Option<Self>, Failure> {
        let asked: Asked = request.query().unwrap_or_default();
        let page = asked.page.parse::<i64>().unwrap_or(1).max(1);
        let search = asked.search(page, zone);
        let (found, saved, executors) = tokio::join!(
            read_answer::<Found>(async {
                structural_changes::read(visit.engine(), visit.member.clone(), query_in(&search)?)
                    .await
            }),
            saved_settings(request, visit.guild_id()),
            read_answer::<Executors>(structural_changes::read_authors(
                visit.engine(),
                visit.member.clone()
            )),
        );
        let saved = saved?;
        let Some(Found { events, total }) = found else {
            return Ok(None);
        };
        let guild_id = visit.guild_id();
        let pages = (total + BY_PAGE - 1).div_euclid(BY_PAGE).max(1);
        let page_at = |page: i64| asked.address(guild_id, page);
        let settings = if may_manage {
            Some(Settings {
                action: page_at(page),
                is_open: sent.is_some(),
                form: match sent {
                    Some(form) => form,
                    None => settings_form(request, visit, &saved).await,
                },
            })
        } else {
            None
        };
        Ok(Some(Self {
            is_paused: !saved.enabled,
            settings,
            total: text_with("audit_total_events", &[("n", &number(total))]),
            events: events
                .into_iter()
                .map(|event| EventRow::of(event, zone))
                .collect(),
            pages: text_with(
                "audit_page_of",
                &[("page", &number(page)), ("pages", &number(pages))],
            ),
            previous: (page > 1).then(|| page_at(page - 1)),
            next: (page < pages).then(|| page_at(page + 1)),
            filters: Filters::of(
                asked,
                executors.map_or_else(Vec::new, |answer| answer.executors),
                guild_id,
            ),
        }))
    }
}

/// The settings the member sent.
pub async fn sent_settings(request: &Page, visit: &Visit) -> Result<ChangeRecording, DbErr> {
    let saved = saved_settings(request, visit.guild_id()).await?;
    Ok(settings_form(request, visit, &saved).await)
}

/// What is kept; without a row, what the bot does then.
async fn saved_settings(
    request: &Page,
    guild_id: &str,
) -> Result<audit_logger_config::Model, DbErr> {
    let saved = audit_logger_config::Entity::find_by_id(guild_id)
        .one(request.db())
        .await?;
    Ok(saved.unwrap_or_else(|| audit_logger_config::Model {
        guild_id: guild_id.to_string(),
        enabled: false,
        retention_days: 90,
        capture_messages: true,
        capture_members: true,
        capture_roles: true,
        capture_channels: true,
        ignored_channel_ids: None,
        ignored_user_ids: None,
        created_at: now(),
        updated_at: now(),
    }))
}

/// The settings as they were sent, or else as they were last saved.
async fn settings_form(
    request: &Page,
    visit: &Visit,
    saved: &audit_logger_config::Model,
) -> ChangeRecording {
    let mut form = ChangeRecording::from_model(request, ChangeRecording::NAME, saved);
    let channels = saved.ignored_channel_ids.clone().unwrap_or_default();
    let kept: Vec<_> = channels.iter().cloned().map(Some).collect();
    let known = server_choices::writable_channels(visit).await;
    let known = with_missing_choices(
        known.unwrap_or_default(),
        &kept.iter().collect::<Vec<_>>(),
        "#",
    );
    form.offer(known.into_iter().map(|c| (c.id, c.name)).collect());
    if !form.is_submitted() {
        let members = saved.ignored_user_ids.clone().unwrap_or_default();
        form.add_value(ChangeRecording::IGNORED_CHANNELS, &channels.join(","));
        form.add_value(ChangeRecording::IGNORED_MEMBERS, &members.join("\n"));
    }
    form
}
