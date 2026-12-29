//! The settings as the page shows them, all at the same level.
mod arrivals;
mod refused;
mod watched;

use runique::{prelude::*, utils::aliases::ADb};

use arrivals::Arrivals;
use base_writing::format::iso_date;
use entities_protection::{member_report as report, raid_protection_config as settings};
use refused::Refused;
use watched::Watched;

#[derive(Serialize)]
pub struct ReportStats {
    pub pending: i64,
    pub resolved: i64,
    pub dismissed: i64,
}

/// How many reports wait, were handled or were dismissed.
pub(super) async fn report_stats(db: &ADb, data_id: &str) -> Result<ReportStats, DbErr> {
    let counts: Vec<(String, i64)> = report::Entity::find()
        .select_only()
        .column(report::Column::Status)
        .column_as(report::Column::Id.count(), "count")
        .filter(report::Column::GuildId.eq(data_id))
        .group_by(report::Column::Status)
        .into_tuple()
        .all(db)
        .await?;
    let of = |status: &str| {
        counts
            .iter()
            .find(|(counted, _)| counted == status)
            .map_or(0, |(_, count)| *count)
    };
    Ok(ReportStats {
        pending: of("PENDING"),
        resolved: of("RESOLVED"),
        dismissed: of("DISMISSED"),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
    #[serde(flatten)]
    pub arrivals: Arrivals<'a>,
    #[serde(flatten)]
    pub watched: Watched<'a>,
    #[serde(flatten)]
    pub refused: Refused<'a>,
    pub created_at: String,
    pub updated_at: String,
}

pub(crate) fn shown_settings(settings: &settings::Model) -> ShownSettings<'_> {
    ShownSettings {
        guild_id: &settings.guild_id,
        arrivals: Arrivals::of(settings),
        watched: Watched::of(settings),
        refused: Refused::of(settings),
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
