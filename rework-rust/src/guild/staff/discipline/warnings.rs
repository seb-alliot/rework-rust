//! `/staff/warnings`: the warnings given to the staff, the latest first.
//!
//! Giving one stays with the bot: it tells the member, and may demote them.
use runique::prelude::serde_json::json;
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};
use sea_orm::DerivePartialModel;

use crate::{DIRECTORY, enter, record_write, refused, section_closed};
use base_cache::unknown_accounts;
use base_discord::server_content::server;
use base_discord_people::identities::most_asked;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_servers::member_profile as profile;
use entities_team::{staff_member, staff_warning as warning};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const DISCIPLINE: &str = "discipline";

#[derive(Serialize)]
struct WarningsAnswer<'a> {
    warnings: Vec<ListedWarning<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListedWarning<'a> {
    id: &'a str,
    staff_user_id: &'a str,
    staff_display_name: Option<&'a str>,
    staff_avatar_url: Option<&'a str>,
    reason: &'a str,
    issued_by_tag: &'a str,
    created_at: IsoDate,
    expires_at: Option<IsoDate>,
    is_active: bool,
}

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
    let warned: HashSet<&str> = warnings
        .iter()
        .map(|warning| warning.staff_user_id.as_str())
        .collect();
    let issuers: HashSet<&str> = warnings
        .iter()
        .map(|warning| warning.issued_by_user_id.as_str())
        .collect();
    let (warned, issuers) = tokio::join!(
        warned_staff(db, warned),
        usernames(&engine, &data_id, issuers),
    );
    let (warned, issuers) = (warned?, issuers?);

    let warned: HashMap<&str, &Warned> = warned
        .iter()
        .map(|staff| (staff.id.as_str(), staff))
        .collect();
    let warnings = warnings
        .iter()
        .filter_map(|warning| {
            let staff = warned.get(warning.staff_user_id.as_str())?;
            let name = staff.display_name.as_deref();
            let issuer = &warning.issued_by_user_id;
            Some(ListedWarning {
                id: &warning.id,
                staff_user_id: &staff.user_id,
                staff_display_name: name
                    .filter(|name| !name.is_empty())
                    .or(staff.username.as_deref()),
                staff_avatar_url: staff.avatar_url.as_deref(),
                reason: &warning.reason,
                issued_by_tag: issuers.get(issuer).unwrap_or(issuer),
                created_at: IsoDate(warning.created_at),
                expires_at: warning.expires_at.map(IsoDate),
                is_active: warning.is_active,
            })
        })
        .collect();
    Ok(Json(WarningsAnswer { warnings }).into_response())
}

/// What a warning shows of who it was given to.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member::Entity")]
struct Warned {
    id: String,
    user_id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

async fn warned_staff(db: &ADb, lines: HashSet<&str>) -> Result<Vec<Warned>, DbErr> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    staff_member::Entity::find()
        .filter(staff_member::Column::Id.is_in(lines))
        .into_partial_model()
        .all(db)
        .await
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

    let Some((line, reason)) = warning::Entity::find_by_id(warning_id.as_str())
        .select_only()
        .columns([warning::Column::StaffUserId, warning::Column::Reason])
        .filter(warning::Column::GuildId.eq(data_id))
        .into_tuple::<(String, String)>()
        .one(db)
        .await?
    else {
        let why = "api.staff_warning_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };
    let warned = staff_member::Entity::find_by_id(line)
        .select_only()
        .columns([staff_member::Column::Username, staff_member::Column::UserId])
        .into_tuple::<(Option<String>, String)>()
        .one(db)
        .await?;
    warning::Entity::delete_by_id(warning_id).exec(db).await?;

    let name = warned.as_ref().map_or("", |(username, user_id)| {
        let username = username.as_deref();
        username.filter(|name| !name.is_empty()).unwrap_or(user_id)
    });
    let details = format!("Avertissement supprimé pour {name}: {reason}");
    record_write(
        &engine,
        &member,
        "Suppression avertissement staff",
        &details,
    )
    .await;
    Ok(Json(json!({ "ok": true })).into_response())
}
