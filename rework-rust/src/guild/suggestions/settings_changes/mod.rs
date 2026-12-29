//! `PATCH /suggestions/config`: what the server decides about its suggestions.
mod sent_settings;

use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use super::{
    SUGGESTIONS,
    overview::{self, OwnSettings},
    public_message::{self, Look},
    status::Status,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_discord::server_content::server;
use base_scheduling::background::run_in_background;
use base_web::{request::JsonBody, response::Failure};
use entities_community_life::suggestion_config as config;
use guild_core::{
    access::InGuild,
    features::{
        self, Changes,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
};
use sent_settings::{changes_in, channel};

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses a server where the module is off, and anyone but an administrator.
pub(crate) async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, SUGGESTIONS).await?;
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// The settings as the journal tells them.
fn told(config: &OwnSettings<'_>) -> String {
    let either = |is_on: bool, on: &'static str, off: &'static str| if is_on { on } else { off };
    let channel = config.channel_id.as_deref();
    let channel = channel.map_or_else(|| "aucun".to_string(), |id| format!("<#{id}>"));
    let roles = match config.allowed_role_ids.len() {
        0 => "tout le monde peut proposer".to_string(),
        count => format!("{count} rôle(s) autorisé(s) à proposer"),
    };
    let threshold = config.vote_threshold.map_or_else(
        || "aucun".to_string(),
        |votes| {
            format!(
                "{votes}{}",
                either(config.pin_at_threshold, " (épinglé)", "")
            )
        },
    );
    let voters = match (config.show_voters, config.voters_for_moderators) {
        (false, _) => "anonymes",
        (true, true) => "visibles des modérateurs",
        (true, false) => "visibles des admins",
    };
    format!(
        "Salon : {channel}, commentaire {}, votes {} après approbation, {roles}, auteur {}, \
         fil {}, seuil {threshold}, garde-fous : délai {} min, compte {} j, ancienneté {} j, \
         récompense {} XP / {} pièce(s), {} catégorie(s), votants {voters}.",
        either(config.require_comment, "obligatoire", "facultatif"),
        either(config.vote_while_approved, "ouverts", "fermés"),
        either(config.notify_author, "prévenu", "non prévenu"),
        either(config.create_thread, "ouvert", "non"),
        config.cooldown_minutes,
        config.min_account_age_days,
        config.min_member_days,
        config.reward_xp,
        config.reward_coins,
        config.categories.len(),
    )
}

/// `PATCH /suggestions/config`. The settings are the server's own, even inside a
/// network.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(db, &member).await?;
    if !(sent.is_object() || sent.is_array()) {
        return Err(bad_request(&t("api.payload_invalid")));
    }
    let new_channel = sent.get("channelId").map(channel).transpose()?;
    // Without an answer from Discord, whether the roles exist isn't checked.
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let mut changes = changes_in(&sent, guild_id, server)?;
    let own = changes.is_changed();
    if new_channel.is_none() && !own {
        return Err(bad_request(&t("api.bday_empty")));
    }

    let before = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let transaction = db.begin().await?;
    if let Some(channel_id) = new_channel {
        let changes = Changes {
            channel_id: Some(channel_id),
            ..Default::default()
        };
        features::change(&transaction, guild_id, vec![(SUGGESTIONS, changes)]).await?;
    }
    let saved = if own {
        changes.guild_id = Set(guild_id.to_string());
        let saved = create_or_change(&transaction, changes, &[config::Column::GuildId]).await?;
        Some(saved)
    } else {
        before.clone()
    };
    transaction.commit().await?;
    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, live_updates::SUGGESTIONS);

    let channel_id = overview::channel(db, guild_id).await?;
    let config = overview::settings(saved.as_ref(), channel_id);
    let votes = config.vote_while_approved;
    if before.is_some_and(|before| before.vote_while_approved) != votes {
        redraw_approved(&engine, guild_id, votes);
    }
    let entry = journal::Entry {
        module: "Suggestions",
        action: "Mise à jour configuration suggestions",
        details: &told(&config),
        kind: "Manuel",
        channel_id: config.channel_id.as_deref(),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "config": config })).into_response())
}

/// The votes of what is approved open or close: its messages follow, without the page
/// waiting for them.
fn redraw_approved(engine: &AEngine, guild_id: &str, votes_while_approved: bool) {
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    run_in_background("messages des suggestions approuvées", async move {
        let db = &engine.db;
        let data_id = data_server(db, &guild_id).await;
        let look = Look::of(db, &guild_id, votes_while_approved).await;
        public_message::refresh_all(db, &look, &data_id, Some(Status::Approved)).await
    });
}
