//! What the leaderboards of a server share: their pages, the members a search
//! is about, where a score stands, and who the lines are.
use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, QueryTrait};
use sea_query::{Asterisk, Func};

use crate::{
    common::sent_values::number,
    discord::identities::Identity,
    entities::member_profile::{Column as Profile, Entity as Profiles},
};

pub(super) const PAGE_SIZE: u64 = 25;
/// The members a search keeps at most.
const MOST_SEARCHED: u64 = 500;
/// From how many digits a search may be a Discord identifier.
const SHORTEST_ID: usize = 5;

/// The page asked for in a leaderboard, and how many it has.
pub(super) struct Page {
    pub number: u64,
    pub count: u64,
}

impl Page {
    /// `asked` brought back within the pages of `total` lines.
    pub fn of(asked: Option<&str>, total: u64) -> Self {
        let count = Ord::max(1, total.div_ceil(PAGE_SIZE));
        let asked = asked.and_then(|asked| number(Some(&json!(asked))));
        let number = Ord::min(asked.unwrap_or(1.0).floor().max(1.0) as u64, count);
        Self { number, count }
    }

    /// How many lines come before the page.
    pub fn skipped(&self) -> u64 {
        (self.number - 1) * PAGE_SIZE
    }
}

/// The members a search is about.
pub(super) struct Searched {
    pub user_ids: Vec<String>,
    /// Whether others may have been left out.
    pub is_limited: bool,
}

/// The members of the server whose name looks like `search`, whatever its case
/// and its accents, and the one it is the identifier of; `None` for no search.
pub(super) async fn searched(
    db: &ADb,
    data_id: &str,
    search: &str,
) -> Result<Option<Searched>, DbErr> {
    let search = search.trim();
    if search.is_empty() {
        return Ok(None);
    }
    let mut user_ids = match named_like(db, data_id, holding_without_accents(search)).await {
        Ok(user_ids) => user_ids,
        // A database without the `unaccent` extension searches with accents.
        Err(error) => {
            tracing::warn!(%error, "recherche de pseudos sans `unaccent`");
            let like = like_pattern("%", search, "%");
            let holding = Condition::any()
                .add(Profile::Username.ilike(like.clone()))
                .add(Profile::DisplayName.ilike(like.clone()))
                .add(Profile::GlobalName.ilike(like.clone()))
                .add(Profile::UserTag.ilike(like));
            named_like(db, data_id, holding).await?
        }
    };
    let is_id = search.len() >= SHORTEST_ID && search.bytes().all(|byte| byte.is_ascii_digit());
    if is_id && !user_ids.iter().any(|user_id| user_id == search) {
        user_ids.push(search.to_string());
    }
    Ok(Some(Searched {
        is_limited: user_ids.len() as u64 >= MOST_SEARCHED,
        user_ids,
    }))
}

/// The profiles one of whose names holds `search`.
fn holding_without_accents(search: &str) -> Condition {
    use sea_query::ExprTrait;

    let plain = |text: Expr| Expr::from(Func::lower(Func::cust("unaccent").arg(text)));
    [
        Profile::Username,
        Profile::DisplayName,
        Profile::GlobalName,
        Profile::UserTag,
    ]
    .into_iter()
    .fold(Condition::any(), |names, name| {
        let name = Func::coalesce([Expr::col((Profiles, name)), Expr::val("")]);
        let place = Func::cust("strpos").args([plain(name.into()), plain(Expr::val(search))]);
        names.add(Expr::from(place).gt(0))
    })
}

async fn named_like(db: &ADb, data_id: &str, names: Condition) -> Result<Vec<String>, DbErr> {
    Profiles::find()
        .select_only()
        .column(Profile::UserId)
        .filter(Profile::GuildId.eq(data_id))
        .filter(names)
        .limit(MOST_SEARCHED)
        .into_tuple()
        .all(db)
        .await
}

/// Where each of `scores` stands among the lines of `everyone`: the bot counts
/// once for each line shown, here the database counts them all in one reading.
pub(super) async fn places<E: EntityTrait>(
    db: &ADb,
    everyone: Select<E>,
    score: E::Column,
    scores: &[i32],
) -> Result<HashMap<i32, i64>, DbErr> {
    let Some(lowest) = scores.iter().copied().min() else {
        return Ok(HashMap::new());
    };
    let mut counting = everyone.select_only().filter(score.gt(lowest));
    for (at, value) in scores.iter().enumerate() {
        let above = Condition::all().add(score.gt(*value));
        counting = counting.expr_as(
            Func::count(Expr::col(Asterisk)).filter(above),
            format!("above_{at}"),
        );
    }
    let Some(counted) = db.query_one(counting.as_query()).await? else {
        return Ok(HashMap::new());
    };
    scores
        .iter()
        .enumerate()
        .map(|(at, value)| Ok((*value, counted.try_get_by_index::<i64>(at)? + 1)))
        .collect()
}

/// A line with the name and the picture of its member, `null` for someone
/// nobody knows.
pub(super) fn with_identity(mut line: Value, who: Option<&Identity>) -> Value {
    let avatar_url = who
        .and_then(|who| who.avatar_url.as_deref())
        .filter(|url| !url.is_empty());
    line["displayName"] = json!(who.map(|who| &who.name));
    line["avatarUrl"] = json!(avatar_url);
    line
}

/// The members `lines` are about.
pub(super) fn members_of(lines: &[Value]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|line| line["userId"].as_str())
        .collect()
}

/// Each of `lines` with the name and the picture of its member.
pub(super) fn all_with_identity(
    lines: Vec<Value>,
    identities: &HashMap<String, Identity>,
) -> Vec<Value> {
    lines
        .into_iter()
        .map(|line| {
            let who = line["userId"].as_str().and_then(|id| identities.get(id));
            with_identity(line, who)
        })
        .collect()
}
