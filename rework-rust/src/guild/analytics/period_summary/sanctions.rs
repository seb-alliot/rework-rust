//! The sanctions of a period, who gave them and who received them, and the
//! latest of the server.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{ActiveEnum, DerivePartialModel};

use super::{UNKNOWN, members::Faces, period::Period};
use base_writing::format::iso_date;
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};

/// The members of each ranking.
const MOST_RANKED: usize = 10;
const LATEST_SHOWN: u64 = 20;

type Row = (SanctionType, String, Option<String>, String, Option<String>);

/// A sanction of the period.
pub(super) struct Given {
    kind: SanctionType,
    moderator_id: String,
    moderator_tag: Option<String>,
    target_id: String,
    target_tag: Option<String>,
}

impl Given {
    pub fn moderator(&self) -> (&str, Option<&str>) {
        (&self.moderator_id, self.moderator_tag.as_deref())
    }

    pub fn target(&self) -> (&str, Option<&str>) {
        (&self.target_id, self.target_tag.as_deref())
    }

    pub fn is_warning(&self) -> bool {
        self.kind == SanctionType::Warn
    }

    pub fn is_ban(&self) -> bool {
        matches!(self.kind, SanctionType::Ban | SanctionType::TempBan)
    }
}

pub(super) async fn given(db: &ADb, data_id: &str, period: &Period) -> Result<Vec<Given>, DbErr> {
    let rows = sanction::Entity::find()
        .select_only()
        .columns([
            sanction::Column::Kind,
            sanction::Column::ModeratorUserId,
            sanction::Column::ModeratorTag,
            sanction::Column::TargetUserId,
            sanction::Column::TargetTag,
        ])
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::CreatedAt.gte(period.start))
        .filter(sanction::Column::CreatedAt.lte(period.end))
        .into_tuple::<Row>()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(kind, moderator_id, moderator_tag, target_id, target_tag)| Given {
                kind,
                moderator_id,
                moderator_tag,
                target_id,
                target_tag,
            },
        )
        .collect())
}

/// How many sanctions of the server are in force, whatever the period.
pub(super) async fn active(db: &ADb, data_id: &str) -> Result<u64, DbErr> {
    sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .count(db)
        .await
}

/// How many of each kind; a temporary ban is a ban.
pub(super) struct Kinds {
    pub warns: usize,
    pub kicks: usize,
    pub timeouts: usize,
    pub bans: usize,
}

impl Kinds {
    pub fn of(sanctions: &[Given]) -> Self {
        let count = |wanted: SanctionType| {
            sanctions
                .iter()
                .filter(|given| given.kind == wanted)
                .count()
        };
        Self {
            warns: count(SanctionType::Warn),
            kicks: count(SanctionType::Kick),
            timeouts: count(SanctionType::Timeout),
            bans: sanctions.iter().filter(|given| given.is_ban()).count(),
        }
    }
}

/// A member and how many sanctions name them.
pub(super) struct Met<'a> {
    pub user_id: &'a str,
    pub tag: &'a str,
    pub count: usize,
}

/// The members met the most, each under the first name met. Equal ones stay in
/// the order they were met.
pub(super) fn most_met<'a>(
    people: impl Iterator<Item = (&'a str, Option<&'a str>)>,
) -> Vec<Met<'a>> {
    let mut ranking: Vec<Met<'a>> = Vec::new();
    let mut place_of: HashMap<&str, usize> = HashMap::new();
    for (user_id, tag) in people {
        let place = *place_of.entry(user_id).or_insert_with(|| {
            ranking.push(Met {
                user_id,
                tag: tag.unwrap_or(UNKNOWN),
                count: 0,
            });
            ranking.len() - 1
        });
        ranking[place].count += 1;
    }
    ranking.sort_by_key(|met| std::cmp::Reverse(met.count));
    ranking.truncate(MOST_RANKED);
    ranking
}

/// One of the latest sanctions of the server.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "sanction::Entity")]
pub(super) struct Latest {
    id: String,
    kind: SanctionType,
    target_user_id: String,
    target_tag: Option<String>,
    moderator_user_id: String,
    moderator_tag: Option<String>,
    reason: String,
    created_at: NaiveDateTime,
}

impl Latest {
    pub fn people(&self) -> [&str; 2] {
        [&self.target_user_id, &self.moderator_user_id]
    }
}

pub(super) async fn latest(db: &ADb, data_id: &str) -> Result<Vec<Latest>, DbErr> {
    sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(data_id))
        .order_by_desc(sanction::Column::CreatedAt)
        .limit(LATEST_SHOWN)
        .into_partial_model()
        .all(db)
        .await
}

/// The same with the pictures of both members.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSanction<'a> {
    pub id: &'a str,
    #[serde(rename = "type")]
    pub kind: String,
    pub target_user_id: &'a str,
    pub target_tag: &'a str,
    pub target_avatar_url: Option<&'a str>,
    pub moderator_user_id: &'a str,
    pub moderator_tag: &'a str,
    pub moderator_avatar_url: Option<&'a str>,
    pub reason: &'a str,
    pub created_at: String,
}

pub(super) fn sanctions_as_json<'a>(
    latest: &'a [Latest],
    faces: &'a Faces,
) -> Vec<ShownSanction<'a>> {
    latest
        .iter()
        .map(|sanction| ShownSanction {
            id: &sanction.id,
            kind: sanction.kind.to_value(),
            target_user_id: &sanction.target_user_id,
            target_tag: sanction.target_tag.as_deref().unwrap_or(UNKNOWN),
            target_avatar_url: faces.picture(&sanction.target_user_id),
            moderator_user_id: &sanction.moderator_user_id,
            moderator_tag: sanction.moderator_tag.as_deref().unwrap_or(UNKNOWN),
            moderator_avatar_url: faces.picture(&sanction.moderator_user_id),
            reason: &sanction.reason,
            created_at: iso_date(&sanction.created_at),
        })
        .collect()
}
