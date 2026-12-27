//! `/linked-accounts`: the links between accounts, which those who moderate read.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
    utils::aliases::ADb,
};

use super::{Doing, enter};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_sanctions::linked_account::{Column, Entity, Model};
use entities_servers::member_profile as profile;
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

/// [`enter`], then refuses those in the staff who don't moderate: the links
/// aren't theirs to read or change.
pub(super) async fn enter_as_moderator(
    db: &ADb,
    member: &InGuild,
    doing: Doing,
) -> Result<(), Failure> {
    enter(db, member, doing).await?;
    if member.access.can_moderate() {
        Ok(())
    } else {
        Err(Failure::refused(StatusCode::FORBIDDEN, &t("api.forbidden")))
    }
}

#[derive(Serialize)]
struct LinksAnswer<'a> {
    data: Vec<ShownLink<'a>>,
    total: u64,
    page: u64,
    limit: u64,
}

/// A link with its two accounts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownLink<'a> {
    id: &'a str,
    guild_id: &'a str,
    user1_id: &'a str,
    user2_id: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
    reason: Option<&'a str>,
    metadata: Option<&'a Value>,
    linked_by_user_id: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
    user1: Account<'a>,
    user2: Account<'a>,
}

/// An account under the name and the picture of its profile.
#[derive(Clone, Copy, Serialize)]
struct Account<'a> {
    tag: Option<&'a str>,
    avatar: Option<&'a str>,
}

impl<'a> ShownLink<'a> {
    fn of(link: &'a Model, user1: Account<'a>, user2: Account<'a>) -> Self {
        Self {
            id: &link.id,
            guild_id: &link.guild_id,
            user1_id: &link.user1_id,
            user2_id: &link.user2_id,
            kind: link.kind.db_value(),
            status: link.status.db_value(),
            reason: link.reason.as_deref(),
            metadata: link.metadata.as_ref(),
            linked_by_user_id: link.linked_by_user_id.as_deref(),
            created_at: IsoDate(link.created_at),
            updated_at: IsoDate(link.updated_at),
            user1,
            user2,
        }
    }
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
    let profiles: HashMap<&str, Account> = profiles
        .iter()
        .map(|(id, username, avatar)| {
            let account = Account {
                tag: username.as_deref(),
                avatar: avatar.as_deref(),
            };
            (id.as_str(), account)
        })
        .collect();
    // An account without a profile shows under its identifier.
    let shown = |user_id| {
        profiles.get(user_id).copied().unwrap_or(Account {
            tag: Some(user_id),
            avatar: None,
        })
    };
    let answer = LinksAnswer {
        data: links
            .iter()
            .map(|link| ShownLink::of(link, shown(&link.user1_id), shown(&link.user2_id)))
            .collect(),
        total,
        page,
        limit: size,
    };
    Ok(Json(answer).into_response())
}
