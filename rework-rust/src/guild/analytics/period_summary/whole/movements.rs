//! Day by day, who came, who left and by which invitation. Read by week, the
//! period is too long to name them.
use runique::prelude::*;

use super::{super::name_or_unknown, Reading};
use crate::reading::periods::key;
use base_writing::format::IsoDate;
use entities_measures::member_invite as invite;
use entities_servers::member_profile as profile;

const MOST_READ: u64 = 2000;

#[derive(Default)]
pub(super) struct Movements(HashMap<String, OfDay>);

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfDay {
    pub member_joins: Vec<Joined>,
    pub member_leaves: Vec<Left>,
    pub invites: Vec<Invited>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub joined_at: IsoDate,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub left_at: IsoDate,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invited {
    pub user_id: String,
    pub invite_code: Option<String>,
    pub inviter_id: Option<String>,
    pub inviter_tag: Option<String>,
    pub joined_at: IsoDate,
    pub left_at: Option<IsoDate>,
}

type Row = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    NaiveDateTime,
);

impl Movements {
    pub(super) async fn read(of: Reading<'_>) -> Result<Self, DbErr> {
        if of.period.by_week() {
            return Ok(Self::default());
        }
        let (start, end) = (of.period.start, of.period.end);
        let moved = |date: profile::Column| {
            search!(profile::Entity => GuildId eq of.data_id, IsBot eq false)
                .filter(date.gte(start))
                .filter(date.lte(end))
                .into_select()
                .select_only()
                .columns([
                    profile::Column::UserId,
                    profile::Column::DisplayName,
                    profile::Column::GlobalName,
                    profile::Column::Username,
                    profile::Column::AvatarUrl,
                    date,
                ])
                .limit(MOST_READ)
                .into_tuple::<Row>()
                .all(of.db)
        };
        let (joined, left, invited) = tokio::try_join!(
            moved(profile::Column::GuildJoinedAt),
            moved(profile::Column::GuildLeftAt),
            search!(invite::Entity =>
                GuildId eq of.guild_id, JoinedAt gte start, JoinedAt lte end)
            .limit(MOST_READ)
            .all(of.db),
        )?;
        let mut days: HashMap<String, OfDay> = HashMap::new();
        let shown = |names: [Option<String>; 3]| {
            let name = names.into_iter().flatten().next();
            name_or_unknown(name.as_deref()).into_owned()
        };
        for (user_id, chosen, global, account, avatar_url, at) in joined {
            let day = days.entry(key(at.date())).or_default();
            day.member_joins.push(Joined {
                user_id,
                name: shown([chosen, global, account]),
                avatar_url,
                joined_at: IsoDate(at),
            });
        }
        for (user_id, chosen, global, account, avatar_url, at) in left {
            let day = days.entry(key(at.date())).or_default();
            day.member_leaves.push(Left {
                user_id,
                name: shown([chosen, global, account]),
                avatar_url,
                left_at: IsoDate(at),
            });
        }
        for one in invited {
            let day = days.entry(key(one.joined_at.date())).or_default();
            day.invites.push(Invited {
                user_id: one.user_id,
                invite_code: one.invite_code,
                inviter_id: one.inviter_id,
                inviter_tag: one.inviter_tag,
                joined_at: IsoDate(one.joined_at),
                left_at: one.left_at.map(IsoDate),
            });
        }
        Ok(Self(days))
    }

    pub(super) fn of(&self, day: &str) -> &OfDay {
        static NOBODY: OfDay = OfDay {
            member_joins: Vec::new(),
            member_leaves: Vec::new(),
            invites: Vec::new(),
        };
        self.0.get(day).unwrap_or(&NOBODY)
    }
}
