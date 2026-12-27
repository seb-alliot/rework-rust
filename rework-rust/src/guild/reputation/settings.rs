//! `PATCH /reputation/config`: how many thanks a day, what they earn, who may
//! give them and the roles the points bring.
use runique::{prelude::*, translation::t};
use sea_orm::{ActiveValue, TransactionTrait};

use super::{
    REPUTATION,
    overview::{ShownSettings, settings as shown},
};
use crate::formulaires::{ReputationSettings, TierEditor};
use base_bot::told::live_updates::{self, tell_pages};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_discord::server_content::server::server;
use base_web::{request::JsonBody, response::Failure};
use entities_progression::{reputation_config as config, reputation_tier as tier};
use guild_core::{
    access::Own,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses a tier whose role isn't on the server. `@everyone` has the
/// identifier of the server: giving it would change nothing. When Discord
/// doesn't answer, the roles are taken as they are.
async fn check_roles(guild_id: &str, tiers: &[(i32, String)]) -> Result<(), Failure> {
    let asked = server(guild_id).await.ok();
    let known = asked.as_deref().and_then(Option::as_ref);
    let is_missing = |role_id: &str| {
        role_id == guild_id
            || known.is_some_and(|server| server.roles.iter().all(|role| role.id != role_id))
    };
    if tiers.iter().any(|(_, role_id)| is_missing(role_id)) {
        return Err(bad_request(&t("api.reputation_tier_role_missing")));
    }
    Ok(())
}

/// What the journal tells of the settings now in force.
fn told(saved: &config::Model, tiers: usize) -> String {
    let reaction = if saved.reaction_enabled {
        saved
            .reaction_emojis
            .as_deref()
            .unwrap_or_default()
            .join(" ")
    } else {
        "non".to_string()
    };
    format!(
        "Limite par jour : {} vote(s), réaction : {reaction}, gains : {} XP / {} pièce(s), \
         {tiers} palier(s), annonce : {}, garde-fous : compte {} j, ancienneté {} j, \
         même membre tous les {} j, {} rôle(s) et {} salon(s) exclus.",
        saved.daily_limit,
        saved.xp_per_rep,
        saved.coins_per_rep,
        saved.announce_channel_id.as_deref().unwrap_or("aucune"),
        saved.min_account_age_days,
        saved.min_member_days,
        saved.same_member_cooldown_days,
        saved.excluded_role_ids.as_deref().unwrap_or_default().len(),
        saved
            .excluded_channel_ids
            .as_deref()
            .unwrap_or_default()
            .len(),
    )
}

#[derive(Serialize)]
pub struct ConfigAnswer<'a> {
    pub config: ShownSettings<'a>,
}

/// `PATCH /reputation/config`: only what is sent changes. The tiers sent
/// replace all of those in place.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::of(db, &member, REPUTATION)
        .await?
        .rights(REPUTATION);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    if !body.is_object() {
        return Err(bad_request(&t("api.payload_invalid")));
    }
    let mut row = ReputationSettings::read(&body)?;
    let tiers = TierEditor::read(&body, &mut row)?;
    if !row.is_changed() && tiers.is_none() {
        return Err(bad_request(&t("api.nothing_to_update")));
    }
    if let Some(tiers) = &tiers {
        check_roles(guild_id, tiers).await?;
    }
    let data_id = data_server(db, guild_id).await;

    // A reaction without any emoji would do nothing, without a word.
    let is_reaction_on = match &row.reaction_enabled {
        ActiveValue::Set(is_on) => Some(*is_on),
        _ => None,
    };
    let emojis = match &row.reaction_emojis {
        ActiveValue::Set(emojis) => emojis.clone(),
        _ => None,
    };
    if is_reaction_on == Some(true) || emojis.as_ref().is_some_and(Vec::is_empty) {
        let current: Option<(bool, Option<Vec<String>>)> =
            config::Entity::find_by_id(data_id.as_str())
                .select_only()
                .columns([
                    config::Column::ReactionEnabled,
                    config::Column::ReactionEmojis,
                ])
                .into_tuple()
                .one(db)
                .await?;
        let (was_on, current) = current.unwrap_or_default();
        let has_emoji = emojis.or(current).is_some_and(|emojis| !emojis.is_empty());
        if is_reaction_on.unwrap_or(was_on) && !has_emoji {
            return Err(bad_request(&t("api.reputation_reaction_without_emoji")));
        }
    }

    let transaction = db.begin().await?;
    row.guild_id = Set(data_id.clone());
    let saved = create_or_change(&transaction, row, &[config::Column::GuildId]).await?;
    let tiers = if let Some(tiers) = tiers {
        tier::Entity::delete_many()
            .filter(tier::Column::GuildId.eq(data_id.as_str()))
            .exec(&transaction)
            .await?;
        if !tiers.is_empty() {
            let rows = tiers.iter().map(|(threshold, role_id)| tier::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.clone()),
                threshold: Set(*threshold),
                role_id: Set(role_id.clone()),
            });
            tier::Entity::insert_many(rows)
                .exec_without_returning(&transaction)
                .await?;
        }
        // Those just written, already from the lowest.
        tiers
    } else {
        tier::Entity::find()
            .select_only()
            .columns([tier::Column::Threshold, tier::Column::RoleId])
            .filter(tier::Column::GuildId.eq(data_id.as_str()))
            .order_by_asc(tier::Column::Threshold)
            .into_tuple::<(i32, String)>()
            .all(&transaction)
            .await?
    };
    transaction.commit().await?;

    let details = told(&saved, tiers.len());
    let entry = journal::Entry {
        module: "Réputation",
        action: "Mise à jour configuration Réputation",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, guild_id).await;
    tell_pages(guild_id, live_updates::REPUTATION);
    let config = shown(Some(&saved), &tiers);
    Ok(Json(ConfigAnswer { config }).into_response())
}
