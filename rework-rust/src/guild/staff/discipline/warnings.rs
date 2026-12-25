//! `/staff/warnings`: the warnings given to the staff, the latest first.
//!
//! Giving one stays with the bot: it tells the member, and may demote them.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};

use crate::{DIRECTORY, enter, record_write, refused, section_closed};
use base_cache::unknown_accounts;
use base_discord::server_content::server;
use base_discord_people::identities::most_asked;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::member_profile as profile;
use entities_team::{staff_member, staff_warning as warning};
use guild_core::{
    access::InGuild, features::sections::Sections, network::data_server, staff_rows::staff_by_id,
};

const DISCIPLINE: &str = "discipline";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let open = Sections::of(db, &member, DIRECTORY).await?;
    if !member.access.can_manage_settings() && !open.rights(DISCIPLINE).can_view {
        return Err(section_closed());
    }

    let data_id = data_server(db, &member.guild_id).await;
    let warnings = warning::Entity::find()
        .filter(warning::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(warning::Column::CreatedAt)
        .all(db)
        .await?;
    let warned: Vec<&str> = warnings
        .iter()
        .map(|warning| warning.staff_user_id.as_str())
        .collect();
    let issuers: HashSet<&str> = warnings
        .iter()
        .map(|warning| warning.issued_by_user_id.as_str())
        .collect();
    let (warned, issuers) = tokio::join!(
        staff_by_id(db, warned.into_iter()),
        usernames(&engine, &data_id, issuers),
    );
    let (warned, issuers) = (warned?, issuers?);

    let warnings: Vec<Value> = warnings
        .iter()
        .filter_map(|warning| {
            let staff = warned.get(&warning.staff_user_id)?;
            let name = staff
                .display_name
                .as_ref()
                .filter(|name| !name.is_empty())
                .or(staff.username.as_ref());
            let issuer = &warning.issued_by_user_id;
            Some(json!({
                "id": warning.id,
                "staffUserId": staff.user_id,
                "staffDisplayName": name,
                "staffAvatarUrl": staff.avatar_url,
                "reason": warning.reason,
                "issuedByTag": issuers.get(issuer).unwrap_or(issuer),
                "createdAt": iso_date(&warning.created_at),
                "expiresAt": warning.expires_at.as_ref().map(iso_date),
                "isActive": warning.is_active,
            }))
        })
        .collect();
    Ok(Json(json!({ "warnings": warnings })).into_response())
}

/// The account name of `user_ids`: the one the bot saw last on the server,
/// else Discord's. Someone neither names is left out.
async fn usernames(
    engine: &AEngine,
    data_id: &str,
    user_ids: HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let mut names = kept_usernames(&engine.db, data_id, &user_ids).await?;
    let nameless: Vec<&str> = user_ids
        .into_iter()
        .filter(|id| !names.contains_key(*id))
        .collect();
    let unknown = unknown_accounts::unknown_among(engine, &nameless).await;

    let mut answers = JoinSet::new();
    let to_ask = nameless.into_iter().filter(|id| !unknown.contains(*id));
    for user_id in to_ask.take(most_asked()) {
        let user_id = user_id.to_string();
        answers.spawn(async move {
            let account = server::ask_user(&user_id).await;
            (user_id, account)
        });
    }
    while let Some(answer) = answers.join_next().await {
        match answer {
            Ok((user_id, Ok(Some(account)))) => {
                names.insert(user_id, account.username);
            }
            Ok((user_id, Ok(None))) => unknown_accounts::remember(engine, &user_id).await,
            Ok((_, Err(error))) => tracing::warn!(%error, "compte Discord illisible"),
            Err(_) => {}
        }
    }
    Ok(names)
}

async fn kept_usernames(
    db: &ADb,
    data_id: &str,
    user_ids: &HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    let names: Vec<(String, Option<String>)> = profile::Entity::find()
        .select_only()
        .columns([profile::Column::UserId, profile::Column::Username])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;
    Ok(names
        .into_iter()
        .filter_map(|(user_id, name)| Some((user_id, name.filter(|name| !name.is_empty())?)))
        .collect())
}

#[derive(Deserialize)]
pub struct WarningInPath {
    warning_id: String,
}

/// `DELETE /staff/warnings/{warning_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(WarningInPath { warning_id }): Path<WarningInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let Some(warning) = warning::Entity::find_by_id(warning_id)
        .filter(warning::Column::GuildId.eq(data_id))
        .one(db)
        .await?
    else {
        let why = "api.staff_warning_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };
    let warned = staff_member::Entity::find_by_id(warning.staff_user_id.as_str())
        .one(db)
        .await?;
    warning::Entity::delete_by_id(warning.id.as_str())
        .exec(db)
        .await?;

    let name = warned.as_ref().map_or("", |warned| {
        let username = warned.username.as_deref();
        username
            .filter(|name| !name.is_empty())
            .unwrap_or(&warned.user_id)
    });
    let details = format!("Avertissement supprimé pour {name}: {}", warning.reason);
    record_write(
        &engine,
        &member,
        "Suppression avertissement staff",
        &details,
    )
    .await;
    Ok(Json(json!({ "ok": true })).into_response())
}
