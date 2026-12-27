//! `/api/admin/admins` and `/api/admin/blacklist`: who administers Kotbo, and
//! who can't use it. The bot keeps the blacklist in memory: adding to it and
//! removing from it stay there.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, tokio::task::JoinSet, translation::t};

use base_database::whole_row::whole_row;
use base_discord::{
    requests::recent::{Recent, STALE_TTL},
    server_content::server::{User, ask_user},
};
use base_settings::SETTINGS;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use bot_administrators::{Admin, Decision};
use entities_kotbo_admin::{global_admin, global_blacklist};

const IMAGES: &str = "https://cdn.discordapp.com";
const UNKNOWN: &str = "Inconnu";
/// Accounts asked to Discord at the same time: one answered, the next is asked.
const CONCURRENCY: usize = 8;

static ACCOUNTS: LazyLock<Recent<Option<User>>> =
    LazyLock::new(|| Recent::new(STALE_TTL, STALE_TTL));

/// The picture of an account, Discord's own for someone who never set one.
fn picture_of(user: &User) -> String {
    let id = &user.id;
    match user.avatar.as_deref() {
        Some(hash) => {
            let kind = if hash.starts_with("a_") {
                "gif"
            } else {
                "webp"
            };
            format!("{IMAGES}/avatars/{id}/{hash}.{kind}")
        }
        None => {
            let index = id.parse::<u64>().map_or(0, |id| (id >> 22) % 6);
            format!("{IMAGES}/embed/avatars/{index}.png")
        }
    }
}

/// A row with the name and the picture of its account.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WithAccount {
    #[serde(flatten)]
    row: Value,
    username: String,
    avatar_url: Option<String>,
}

async fn with_accounts(rows: Vec<(String, Value)>) -> Vec<WithAccount> {
    let mut to_ask: Vec<String> = rows.iter().map(|(user_id, _)| user_id.clone()).collect();
    let mut known: HashMap<String, (String, String)> = HashMap::new();
    let mut answers = JoinSet::new();
    loop {
        while answers.len() < CONCURRENCY
            && let Some(user_id) = to_ask.pop()
        {
            answers.spawn(async move {
                match ACCOUNTS.get(&user_id, false, ask_user(&user_id)).await {
                    Ok(user) => (*user)
                        .as_ref()
                        .map(|user| (user_id, (user.username.clone(), picture_of(user)))),
                    Err(error) => {
                        tracing::warn!(%error, "compte Discord illisible");
                        None
                    }
                }
            });
        }
        let Some(answer) = answers.join_next().await else {
            break;
        };
        known.extend(answer.ok().flatten());
    }
    rows.into_iter()
        .map(|(user_id, row)| {
            // Listed by their account: each comes once.
            let (username, avatar_url) = match known.remove(&user_id) {
                Some((name, picture)) => (name, Some(picture)),
                None => (UNKNOWN.to_string(), None),
            };
            WithAccount {
                row,
                username,
                avatar_url,
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct AdminsAnswer {
    pub admins: Vec<WithAccount>,
}

/// `GET /api/admin/admins`: the latest first.
pub async fn read_admins(
    Extension(engine): Extension<AEngine>,
    _: Admin,
) -> Result<Response, Failure> {
    let admins = global_admin::Entity::find()
        .order_by_desc(global_admin::Column::CreatedAt)
        .all(&engine.db)
        .await?;
    let rows = admins
        .iter()
        .map(|row| (row.user_id.clone(), whole_row(row)));
    let admins = with_accounts(rows.collect()).await;
    Ok(Json(AdminsAnswer { admins }).into_response())
}

#[derive(Serialize)]
pub struct BlacklistAnswer {
    pub blacklist: Vec<WithAccount>,
}

/// `GET /api/admin/blacklist`: the latest first.
pub async fn read_blacklist(
    Extension(engine): Extension<AEngine>,
    _: Admin,
) -> Result<Response, Failure> {
    let refused = global_blacklist::Entity::find()
        .order_by_desc(global_blacklist::Column::CreatedAt)
        .all(&engine.db)
        .await?;
    let rows = refused
        .iter()
        .map(|row| (row.user_id.clone(), whole_row(row)));
    let refused = with_accounts(rows.collect()).await;
    Ok(Json(BlacklistAnswer { blacklist: refused }).into_response())
}

/// `POST /api/admin/admins`: `{ userId }`, an account Discord knows.
pub async fn add_admin(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let user_id = body.get("userId").and_then(Value::as_str);
    let Some(user_id) = user_id.filter(|id| !id.is_empty()) else {
        return Err(refused("api.discord_id_required"));
    };
    let unknown = || refused("api.discord_account_not_found");
    // It ends up in Discord's address: nothing else gets through.
    if !is_discord_id(user_id) {
        return Err(unknown());
    }
    let account = ask_user(user_id).await.ok().flatten();
    let account = account.ok_or_else(unknown)?;

    global_admin::Entity::insert_many([global_admin::ActiveModel {
        user_id: Set(user_id.to_string()),
        added_by: Set(admin.session.user_id.clone()),
        created_at: Set(Utc::now().naive_utc()),
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;

    let decision = Decision {
        action: "admin.grant",
        target_type: Some("user"),
        target_id: Some(user_id),
        summary: format!(
            "Droits d'administrateur global accordés à {}",
            account.username
        ),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok((StatusCode::CREATED, Json(json!({ "success": true }))).into_response())
}

#[derive(Deserialize)]
pub struct AdminInPath {
    user_id: String,
}

/// `DELETE /api/admin/admins/{user_id}`: anyone but the owner of the bot.
pub async fn remove_admin(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(AdminInPath { user_id }): Path<AdminInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if SETTINGS.discord_owner_id.as_deref() == Some(user_id.as_str()) {
        let why = t("api.bot_owner_not_removable");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    global_admin::Entity::delete_by_id(user_id.as_str())
        .exec(db)
        .await?;

    let decision = Decision {
        action: "admin.revoke",
        target_type: Some("user"),
        target_id: Some(&user_id),
        summary: "Droits d'administrateur global retirés".to_string(),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "success": true })).into_response())
}
