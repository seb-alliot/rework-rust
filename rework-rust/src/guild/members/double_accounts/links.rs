//! `/linked-accounts`: the links between accounts, which those who moderate
//! read, confirm, reject and remove.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Doing, enter, refused};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, request::JsonBody, response::Failure},
    discord::server,
    entities::{
        linked_account::{ActiveModel, Column, Entity, LinkedAccountStatus, Model},
        member_profile as profile,
    },
    guild::{
        access::{InGuild, Own},
        journal,
        network::data_server,
    },
    notifications::sending::{self, Kind, Notice, Severity},
};

const JOURNAL: &str = "Membres";

#[derive(Deserialize)]
pub struct LinkInPath {
    id: String,
}

/// [`enter`], then refuses those in the staff who don't moderate: the links
/// aren't theirs to read or change.
async fn enter_as_moderator(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    enter(db, member, doing).await?;
    if member.access.can_moderate() {
        Ok(())
    } else {
        Err(Failure::refused(StatusCode::FORBIDDEN, &t("api.forbidden")))
    }
}

fn row(link: &Model) -> Value {
    json!({
        "id": link.id,
        "guildId": link.guild_id,
        "user1Id": link.user1_id,
        "user2Id": link.user2_id,
        "type": link.kind.db_value(),
        "status": link.status.db_value(),
        "reason": link.reason,
        "metadata": link.metadata,
        "linkedByUserId": link.linked_by_user_id,
        "createdAt": iso_date(&link.created_at),
        "updatedAt": iso_date(&link.updated_at),
    })
}

/// The most links of a page, and how many it holds unless asked otherwise.
const LARGEST_PAGE: f64 = 200.0;
const USUAL_PAGE: f64 = 50.0;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Paged {
    page: String,
    limit: String,
}

impl Paged {
    /// The number `sent` holds; `usual` for none, for zero and for anything
    /// else.
    fn number(sent: &str, usual: f64) -> f64 {
        let sent = sent.trim().parse::<f64>().ok();
        sent.filter(|number| number.is_finite() && *number != 0.0)
            .unwrap_or(usual)
    }

    fn page(&self) -> u64 {
        Self::number(&self.page, 1.0).max(1.0) as u64
    }

    fn size(&self) -> u64 {
        Self::number(&self.limit, USUAL_PAGE).clamp(1.0, LARGEST_PAGE) as u64
    }
}

/// `GET /linked-accounts?page=&limit=`: the links between accounts, the latest
/// first, each account under the name and picture of its profile.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(paged): Query<Paged>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_as_moderator(db, &member, Doing::Reading).await?;

    let data_id = data_server(db, &member.guild_id).await;
    let (page, size) = (paged.page(), paged.size());
    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id.as_str()));
    let links = of_server()
        .order_by_desc(Column::CreatedAt)
        .offset((page - 1) * size)
        .limit(size)
        .all(db);
    let (links, total) = tokio::try_join!(links, of_server().count(db))?;

    let accounts: HashSet<&str> = links
        .iter()
        .flat_map(|link| [link.user1_id.as_str(), link.user2_id.as_str()])
        .collect();
    let profiles: Vec<(String, Option<String>, Option<String>)> = if accounts.is_empty() {
        Vec::new()
    } else {
        profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::Username,
                profile::Column::AvatarUrl,
            ])
            .filter(profile::Column::GuildId.eq(data_id.as_str()))
            .filter(profile::Column::UserId.is_in(accounts))
            .into_tuple()
            .all(db)
            .await?
    };
    // An account without a profile shows under its identifier.
    let shown = |user_id: &str| match profiles.iter().find(|(id, ..)| id == user_id) {
        Some((_, username, avatar)) => json!({ "tag": username, "avatar": avatar }),
        None => json!({ "tag": user_id, "avatar": null }),
    };
    let links: Vec<Value> = links
        .iter()
        .map(|link| {
            let mut row = row(link);
            row["user1"] = shown(&link.user1_id);
            row["user2"] = shown(&link.user2_id);
            row
        })
        .collect();
    Ok(Json(json!({ "data": links, "total": total, "page": page, "limit": size })).into_response())
}

/// `PATCH /linked-accounts/{id}`: `{ status }`. A confirmed link is told to
/// both accounts.
pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { id }): Path<LinkInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_as_moderator(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let status = match body.get("status") {
        None | Some(Value::Null) => return Err(refused("api.link_status_missing")),
        Some(Value::String(sent)) if sent.is_empty() => {
            return Err(refused("api.link_status_missing"));
        }
        Some(sent) => status_in(sent).ok_or_else(|| refused("api.link_status_invalid"))?,
    };
    let link = of_server(db, &data_id, &id).await?;
    let (first, second) = (link.user1_id.clone(), link.user2_id.clone());

    let mut decided: ActiveModel = link.into();
    decided.status = Set(status.clone());
    let decided = decided.update(db).await?;

    let is_confirmed = status == LinkedAccountStatus::Validated;
    let entry = journal::Entry {
        module: JOURNAL,
        action: if is_confirmed {
            "Validation Compte Lié"
        } else {
            "Rejet Compte Lié"
        },
        details: &format!(
            "Statut: {} | Compte 1: {first} | Compte 2: {second}",
            status.db_value()
        ),
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, &member, entry, accounts_of(&first, &second)).await;
    if is_confirmed {
        let told = Told {
            kind: &sending::ACCOUNTS_LINKED,
            title: "Comptes liés officiellement",
            outcome: "reliés",
            severity: Severity::Success,
        };
        tell_both(db, &member, [first.as_str(), second.as_str()], told).await;
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(row(&decided)).into_response())
}

/// `DELETE /linked-accounts/{id}`: both accounts are told.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { id }): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_as_moderator(db, &member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let link = of_server(db, &data_id, &id).await?;
    let (first, second) = (link.user1_id, link.user2_id);

    Entity::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    let entry = journal::Entry {
        module: JOURNAL,
        action: "Suppression Compte Lié",
        details: &format!("Compte 1: {first} | Compte 2: {second}"),
        kind: "Settings",
        channel_id: None,
    };
    journal::note_about(db, &member, entry, accounts_of(&first, &second)).await;
    let told = Told {
        kind: &sending::ACCOUNTS_UNLINKED,
        title: "Comptes déliés",
        outcome: "séparés",
        severity: Severity::Warning,
    };
    tell_both(db, &member, [first.as_str(), second.as_str()], told).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// The status `sent` names; `None` for anything else.
fn status_in(sent: &Value) -> Option<LinkedAccountStatus> {
    use LinkedAccountStatus::{Pending, Rejected, Validated};
    let sent = sent.as_str()?;
    [Validated, Rejected, Pending]
        .into_iter()
        .find(|status| status.db_value() == sent)
}

/// The link `id` of the server. Another server's isn't found: it could be
/// confirmed or removed from here otherwise.
async fn of_server(db: &ADb, data_id: &str, id: &str) -> Result<Model, Failure> {
    let link = Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    link.ok_or_else(|| Failure::refused(StatusCode::NOT_FOUND, &t("api.link_not_found")))
}

/// What the journal files the entry under.
fn accounts_of(first: &str, second: &str) -> String {
    format!("Comptes: {first} et {second}")
}

/// What both accounts of a link are told about it.
struct Told {
    kind: &'static Kind,
    title: &'static str,
    /// What happened to the accounts, as the message words it.
    outcome: &'static str,
    severity: Severity,
}

/// A notification that can't be sent doesn't undo what it tells.
async fn tell_both(db: &ADb, member: &InGuild, accounts: [&str; 2], told: Told) {
    let guild_id = member.guild_id.as_str();
    let server = server::server(guild_id).await.ok();
    let named = server.as_deref().and_then(Option::as_ref);
    let name = named.map_or("le serveur", |server| server.name.as_str());
    let [first, second] = accounts;
    let message = format!(
        "Vos comptes **<@{first}>** et **<@{second}>** ont été {} sur **{name}**.",
        told.outcome
    );
    for account in accounts {
        let notice = Notice {
            guild_id,
            user_id: account,
            kind: told.kind,
            title: told.title,
            message: &message,
            severity: told.severity,
            link: None,
            actor_id: Some(&member.session.user_id),
            data: None,
        };
        if let Err(error) = sending::send(db, notice).await {
            tracing::warn!(%error, account, "compte non prévenu de sa liaison");
        }
    }
}
