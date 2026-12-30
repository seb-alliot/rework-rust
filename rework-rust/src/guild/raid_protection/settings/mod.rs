//! `/raid-protection`: how the server defends itself against raids, and what
//! waits for the staff: reports, invitations, known scam images.
//!
//! The settings are the server's own, even inside a network. A page writes them
//! with a form of the table (`forms_file_filters::ServerFilters`), between
//! `check_write` and `written`, or with `change`.
mod corrections;
pub mod other_servers;
mod settings_changes;
mod shown_settings;

use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{Doing, enter};
use base_database::db::now;
use base_web::response::Failure;
use entities_protection::{
    invite_approval_request as invite_request, member_report, raid_protection_config as settings,
    scam_image_hash as scam_image,
};
use guild_core::{
    access::{InGuild, Own},
    network::{data_server, data_server_of},
};
use shown_settings::ShownSettings;

pub(crate) use settings_changes::tell_changed;
pub use settings_changes::{change, check_write, configure, tell_settings_changed};
pub(crate) use shown_settings::shown_settings;
pub use shown_settings::{ReportStats, report_stats};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsAnswer<'a> {
    config: ShownSettings<'a>,
    report_stats: ReportStats,
    pending_invites: u64,
    scam_image_count: u64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let report_data_id = data_server_of(db, guild_id, member_report::Entity).await;

    let (settings, report_stats, pending_invites, scam_images) = tokio::try_join!(
        of_server(db, guild_id),
        report_stats(db, &report_data_id),
        search!(invite_request::Entity => GuildId eq guild_id, Status eq "PENDING").count(db),
        scam_image::Entity::find()
            .filter(
                Condition::any()
                    .add(scam_image::Column::GuildId.eq(data_id.as_str()))
                    .add(scam_image::Column::GuildId.is_null()),
            )
            .count(db),
    )?;
    let answer = SettingsAnswer {
        config: shown_settings(&settings),
        report_stats,
        pending_invites,
        scam_image_count: scam_images,
    };
    Ok(Json(answer).into_response())
}

/// The row of the server, for a page that shows some of its settings.
pub async fn settings_of_server(db: &ADb, member: &InGuild) -> Result<settings::Model, Failure> {
    enter(db, member, Doing::Reading).await?;
    Ok(of_server(db, &member.guild_id).await?)
}

/// The settings of the server, written with every switch off the first time
/// the page opens: nothing changes in what the bot does.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<settings::Model, DbErr> {
    if let Some(saved) = search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?
    {
        return Ok(saved);
    }
    let first = settings::ActiveModel {
        guild_id: Set(guild_id.to_owned()),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    settings::Entity::insert_many([first])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    search!(settings::Entity => GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("raid_protection_configs {guild_id}")))
}
