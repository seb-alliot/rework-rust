//! Silent members: who writes, who only listens or reacts, who gives no sign,
//! and who just came. The thresholds and safeguards, the members by status
//! (`?status=`, `?q=`, `?page=` in the address), the cleanups done, and the
//! cleanup in two steps led by `components/analytics/ghosts.js`.
mod bot_answers;
mod cleanup_preview;
mod page_parts;
mod shown_parts;
mod statuses;

use std::fmt::Write as _;

use runique::prelude::*;

use bot_answers::{MembersAnswer, OverviewAnswer, RunsAnswer};
use dashboard_frame::{people::shown_members::MemberFiles, visit::server_choices};
use guild_core::access::Own;
use guild_members::directory::ghost_members;
use page_parts::SearchForm;
use server_analytics_frame::overview::Ask;
use shown_parts::{day_or_never, filters, rows, runs, settings_form, targets, tiles};
use statuses::STATUSES;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{text, text_with},
};

pub use cleanup_preview::CleanupPreview;
pub use page_parts::Ghosts;

const PAGE_SIZE: i64 = 25;

/// What the address asks.
#[derive(Deserialize, Default)]
pub struct Asked {
    status: Option<String>,
    q: Option<String>,
    page: Option<String>,
}

/// `None` when it couldn't be read.
pub async fn load(ask: &Ask<'_>, asked: &Asked, members: &MemberFiles<'_>) -> Option<Ghosts> {
    let settings = ask.settings;
    let status = asked
        .status
        .as_deref()
        .and_then(|asked| STATUSES.iter().find(|status| status.id == asked));
    let search = asked.q.as_deref().map(str::trim).unwrap_or_default();
    let page = asked
        .page
        .as_deref()
        .and_then(|page| page.parse::<i64>().ok())
        .unwrap_or(1)
        .max(1);
    let mut list_path = format!("/ghost-members/members?page={page}&pageSize={PAGE_SIZE}");
    if let Some(status) = status {
        let _ = write!(list_path, "&status={}", status.id);
    }
    if !search.is_empty() {
        let _ = write!(
            list_path,
            "&search={}",
            runique::urlencoding::encode(search)
        );
    }
    let may_manage = ask.visit.member.access.can_manage_settings();
    let (overview, list, done, roles) = tokio::join!(
        read_answer::<OverviewAnswer>(ghost_members::read(
            ask.visit.engine(),
            Own(ask.visit.member.clone())
        )),
        read_answer::<MembersAnswer>(async {
            ghost_members::read_members(
                ask.visit.engine(),
                Own(ask.visit.member.clone()),
                query_in(&list_path)?,
            )
            .await
        }),
        read_answer::<RunsAnswer>(async {
            ghost_members::read_runs(
                ask.visit.engine(),
                Own(ask.visit.member.clone()),
                query_in("/ghost-members/runs")?,
            )
            .await
        }),
        async {
            if may_manage {
                server_choices::roles(ask.visit).await
            } else {
                None
            }
        },
    );
    let overview = overview?;
    let list = list.unwrap_or_default();
    let distribution = &overview.distribution;
    let zone = ask.zone;
    let link = |status: Option<&str>, page: i64| {
        settings.href(
            "ghosts",
            &[
                ("status", status.map(str::to_string)),
                ("q", (!search.is_empty()).then(|| search.to_string())),
                ("page", (page > 1).then(|| page.to_string())),
            ],
        )
    };
    let picked = status.map(|status| status.id);
    let pages = ((list.total as f64 / PAGE_SIZE as f64).ceil() as i64).max(1);
    let config = overview.config.as_ref();
    Some(Ghosts {
        computed: match &distribution.last_computed_at {
            Some(_) => text_with(
                "ghost_last_computed",
                &[(
                    "date",
                    &day_or_never(distribution.last_computed_at.as_deref(), zone),
                )],
            ),
            None => text("ghost_never_computed"),
        },
        may_manage,
        here: format!("{}/ghosts", ask.here),
        tiles: tiles(distribution, picked, &link),
        settings: config
            .filter(|_| may_manage)
            .map(|config| settings_form(config, roles)),
        prune_reason: config
            .map(|config| config.prune_reason.clone())
            .unwrap_or_default(),
        members_count: list.total.to_string(),
        filters: filters(picked, &link),
        search: SearchForm {
            action: settings.address("ghosts"),
            kept: settings.kept_fields(&["status", "q", "page"]),
            status: picked.unwrap_or_default().to_string(),
            value: search.to_string(),
        },
        rows: rows(&list.members, members, zone),
        page_of: text_with(
            "ghost_page_of",
            &[("page", &page.to_string()), ("pages", &pages.to_string())],
        ),
        previous: (page > 1).then(|| link(picked, page - 1)),
        next: (page < pages).then(|| link(picked, page + 1)),
        runs: runs(&done.unwrap_or_default().runs, zone),
        targets: targets(),
    })
}

/// `-` under a minute, then `12 min`, then `3 h`.
fn written_voice(seconds: f64) -> String {
    if seconds < 60.0 {
        return "-".to_string();
    }
    let hours = (seconds / 3600.0).floor();
    if hours > 0.0 {
        format!("{hours} h")
    } else {
        format!("{} min", (seconds / 60.0).floor())
    }
}

fn protection_label(protection: &str) -> String {
    match protection {
        "STAFF" => text("ghost_protection_staff"),
        "BOOSTER" => text("ghost_protection_booster"),
        "PROTECTED_ROLE" => text("ghost_protection_protected_role"),
        "GRACE_PERIOD" => text("ghost_protection_grace_period"),
        "BOT" => text("ghost_protection_bot"),
        other => other.to_string(),
    }
}
