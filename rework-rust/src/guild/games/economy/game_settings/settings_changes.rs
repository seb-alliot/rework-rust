//! `PATCH /economy/config`: what a server changes in the settings of its
//! game. A field left out stays as it is.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use super::settings;
use crate::{
    enter,
    formulaires::{GameSettings, SentSettings, WrongSettings},
    raids::raid_boss_changes::follow_in_next_raid,
    record_write, refused_by_bot,
};
use base_database::db::{read_column, set_if_present};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_games::economy_config::{ActiveModel, Entity};
use entities_servers::guild;
use guild_core::{access::InGuild, network::data_server_of, save};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

/// `PATCH /economy/config`: `{ config }`, whole.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db: &ADb = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        let why = "x5_econcfg_body_missing";
        return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let clans = read_column::<guild::Entity, bool>(
        db,
        guild::Column::ClansEnabled,
        (guild::Column::Id, guild_id),
    );
    let (current, clans) = tokio::try_join!(settings::of_server(db, &data_id), clans)?;
    let are_clans_on = clans.unwrap_or(false);

    let read = match GameSettings::read(&body, &current, are_clans_on) {
        Ok(read) => read,
        Err(WrongSettings::Said(failure)) => return Err(failure),
        Err(WrongSettings::OfBot(why)) => {
            return Err(refused_by_bot(db, &member, WRONG, why, &[]).await);
        }
    };
    let SentSettings {
        columns,
        is_on,
        feeds_clans,
    } = read;
    let row = ActiveModel {
        guild_id: Unchanged(data_id),
        ..columns
    };

    let transaction = db.begin().await?;
    let config = if row.is_changed() {
        row.update(&transaction).await?
    } else {
        current
    };
    if is_on.is_some() || feeds_clans.is_some() {
        let changes = guild::ActiveModel {
            economy_enabled: set_if_present(is_on),
            clan_points_from_rpg: set_if_present(feeds_clans),
            ..Default::default()
        };
        save(&transaction, guild_id, changes).await?;
    }
    transaction.commit().await?;
    if config.raid_enabled {
        follow_in_next_raid(db, &config).await;
    }

    let details = format!(
        "Config éco mise à jour. Économie active: {}, RPG: {}",
        config.enabled, config.rpg_enabled
    );
    let action = "Mise à jour configuration Économie";
    record_write(&engine, &member, "Manuel", action, &details).await;
    let config = settings::with_modules(db, guild_id, &config).await?;
    Ok(answer_of("config", config))
}
