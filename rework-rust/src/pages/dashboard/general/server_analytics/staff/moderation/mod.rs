//! Moderation: the sanctions of the period, then, for the paid offers, their
//! trend by kind, the share of each moderator, the members sanctioned again
//! and what Discord's AutoMod stopped; under it, the audit: the kinds, the
//! most active moderators, the most sanctioned members, the last sanctions.
mod audit;
mod bot_answers;
mod trends;

use runique::prelude::*;

use audit::{Audit, audit};
use bot_answers::{Legacy, TrendsAnswer};
use dashboard_frame::people::shown_members::MemberFiles;
use guild_analytics::team::moderation_trends;
use page_discord_logs::automod_triggers::{self, AutomodTriggers};
use server_analytics_frame::{
    drawing::chart_card::written_number,
    overview::{Ask, read_legacy_as},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::Figure,
    writing::translated_texts::{decimal, text},
};
use trends::{Trends, trends_shown};

/// The kinds of sanction, from the lightest: their place gives their colour.
const KINDS: [(&str, &str); 6] = [
    ("WARN", "anx_mod_warn"),
    ("TIMEOUT", "anx_mod_timeout"),
    ("KICK", "anx_mod_kick"),
    ("SOFTBAN", "anx_mod_softban"),
    ("TEMP_BAN", "anx_mod_tempban"),
    ("BAN", "anx_mod_ban"),
];

/// The lines of a list before « see more ».
const FIRST_LINES: usize = 5;

/// What `components/analytics/moderation.html` shows.
#[derive(Serialize)]
pub struct Moderation {
    figures: Vec<Figure>,
    /// For the paid offers.
    trends: Option<Trends>,
    /// They were asked and the bot didn't answer.
    trends_failed: bool,
    audit: Audit,
}

/// What the address says of the AutoMod's window.
pub type Asked = automod_triggers::Asked;

/// `None` when the bot didn't answer the old reading.
pub async fn load(
    ask: &Ask<'_>,
    asked: &Asked,
    members: &MemberFiles<'_>,
    is_free: bool,
) -> Option<Moderation> {
    let settings = ask.settings;
    let trends_path = format!("/analytics/insights/moderation?{}", settings.period_query());
    let trends = async {
        if is_free {
            (None, None)
        } else {
            tokio::join!(
                read_answer::<TrendsAnswer>(async {
                    moderation_trends::read(
                        ask.visit.engine(),
                        ask.visit.member.clone(),
                        query_in(&trends_path)?,
                    )
                    .await
                }),
                AutomodTriggers::ask_at(
                    ask.visit,
                    asked,
                    ask.zone,
                    settings.href("moderation", &[]),
                ),
            )
        }
    };
    let (legacy, (trends, automod)) = tokio::join!(read_legacy_as::<Legacy>(ask), trends);
    let legacy = legacy?;
    let sanctions = legacy
        .totals
        .as_ref()
        .and_then(|totals| totals.sanctions)
        .unwrap_or_default();
    let per_day = (sanctions / f64::from(settings.days().max(1)) * 10.0).round() / 10.0;
    Some(Moderation {
        figures: vec![
            Figure::new("anx_fact_sanctions", written_number(sanctions)),
            Figure::new(
                "anx_mod_active",
                written_number(
                    legacy
                        .moderation
                        .as_ref()
                        .and_then(|standing| standing.active_sanctions)
                        .unwrap_or_default(),
                ),
            )
            .hint(text("anx_mod_active_hint")),
            Figure::new("anx_mod_per_day", decimal(per_day, 1)),
            Figure::new(
                "anx_mod_moderators",
                written_number(legacy.top_moderators.len() as f64),
            )
            .hint(text("anx_mod_moderators_hint")),
        ],
        trends_failed: !is_free && trends.is_none(),
        trends: trends.map(|answer| trends_shown(&answer, automod, settings.compare, members)),
        audit: audit(&legacy, members, ask.zone),
    })
}

fn kind_label(kind: &str) -> String {
    KINDS
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or_else(|| kind.to_string(), |(_, label)| text(label))
}
