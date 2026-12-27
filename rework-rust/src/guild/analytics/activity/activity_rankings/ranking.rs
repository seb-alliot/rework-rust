//! The members or the channels ranked, with their curves.
use runique::{prelude::*, utils::aliases::ADb};

use super::READ_AHEAD;
use crate::{
    activity::counters::{By, Counter, rows},
    discord_server,
    reading::{
        periods::{Range, day_of_key, days_between},
        scope::Scope,
    },
    share, small_curve,
};
use base_discord::server_content::server::{self, Server};
use base_discord_people::identities::{avatar_of, most_asked, resized};
use entities_servers::member_profile as profile;
use guild_core::network::data_server;
use sea_query::{ExprTrait, Order, SelectStatement};

/// What is ranked, over which days.
pub(super) struct Ranking<'a> {
    pub(super) db: &'a ADb,
    pub(super) guild_id: &'a str,
    pub(super) range: &'a Range,
    pub(super) scope: &'a Scope,
    pub(super) counter: Counter,
    pub(super) listed: usize,
}

/// The name, the picture and whether it is a bot.
type Who = (Option<String>, Option<String>, bool);

/// A member or a channel of the ranking.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedItem {
    pub id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub value: i64,
    pub previous: i64,
    pub share: f64,
    pub spark: Vec<i64>,
    /// A channel that isn't on the server any more; said of no other.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
}

/// The total, the one before, the list, and whether Discord answered.
pub(super) type Ranked = (i64, i64, Vec<RankedItem>, bool);

/// The channel `id` counts for: a thread counts for its channel.
fn around<'a>(server: Option<&'a Server>, id: &'a str) -> &'a str {
    server.map_or(id, |server| server.channel_around(id))
}

/// Who the members ranked are.
#[derive(Default)]
struct Known {
    members: HashMap<String, Who>,
    /// Those without a profile Discord says aren't on the server.
    strangers: Vec<String>,
    /// Discord didn't answer for some.
    is_cut_short: bool,
}

impl Known {
    fn is_listed(&self, id: &str, with_bots: bool) -> bool {
        match self.members.get(id) {
            Some((.., is_bot)) => with_bots || !is_bot,
            None => !self.strangers.iter().any(|stranger| stranger == id),
        }
    }
}

impl Ranking<'_> {
    fn sums(&self, days: &(String, String), by: &[By]) -> SelectStatement {
        self.counter.sums(self.guild_id, self.scope, days, by)
    }

    /// Day by day over the period, one curve for each `group` of the ids.
    async fn curves(
        &self,
        by: By,
        ids: &[&str],
        group: impl Fn(&str) -> String,
    ) -> Result<HashMap<String, Vec<i64>>, DbErr> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let mut daily = self.sums(&self.range.keys(), &[by, By::Day]);
        Counter::among(&mut daily, by, ids);
        let days = usize::try_from(self.range.days).unwrap_or(0);
        let mut curves: HashMap<String, Vec<i64>> = HashMap::new();
        for (id, day, value) in rows::<(String, String, i64)>(self.db, &daily).await? {
            let curve = curves.entry(group(&id)).or_insert_with(|| vec![0; days]);
            let place = day_of_key(&day)
                .and_then(|day| usize::try_from(days_between(self.range.start, day) - 1).ok());
            if let Some(point) = place.and_then(|place| curve.get_mut(place)) {
                *point += value;
            }
        }
        Ok(curves)
    }

    fn curve(&self, curves: &HashMap<String, Vec<i64>>, id: &str) -> Vec<i64> {
        let days = usize::try_from(self.range.days).unwrap_or(0);
        match curves.get(id) {
            Some(curve) => small_curve(curve),
            None => small_curve(&vec![0; days]),
        }
    }

    pub(super) async fn members(&self, with_bots: bool) -> Result<Ranked, DbErr> {
        let mut first = self.sums(&self.range.keys(), &[By::Member]);
        first
            .and_having(self.counter.sum().gt(0))
            .order_by_expr(self.counter.sum(), Order::Desc)
            .order_by_expr(Expr::col(By::Member.column()), Order::Asc)
            .limit(self.listed as u64 + READ_AHEAD);
        let first: Vec<(String, i64)> = rows(self.db, &first).await?;
        let ids: Vec<&str> = first.iter().map(|(id, _)| id.as_str()).collect();
        let mut known = self.known(&ids).await?;
        // Someone Discord doesn't know either is left out, someone it wasn't
        // asked about is listed without a name.
        let kept: Vec<&(String, i64)> = first
            .iter()
            .filter(|(id, _)| known.is_listed(id, with_bots))
            .take(self.listed)
            .collect();
        let kept_ids: Vec<&str> = kept.iter().map(|(id, _)| id.as_str()).collect();

        let previous = async {
            if kept_ids.is_empty() {
                return Ok(Vec::new());
            }
            let mut sums = self.sums(&self.range.previous_keys(), &[By::Member]);
            Counter::among(&mut sums, By::Member, &kept_ids);
            rows::<(String, i64)>(self.db, &sums).await
        };
        let total = |days: (String, String)| async move {
            let sums: Vec<Option<i64>> = rows(self.db, &self.sums(&days, &[])).await?;
            Ok::<i64, DbErr>(sums.into_iter().flatten().sum())
        };
        let (previous, curves, total, total_before) = tokio::try_join!(
            previous,
            self.curves(By::Member, &kept_ids, str::to_string),
            total(self.range.keys()),
            total(self.range.previous_keys()),
        )?;
        let previous: HashMap<String, i64> = previous.into_iter().collect();
        let items = kept
            .into_iter()
            .map(|(id, value)| {
                let (name, avatar_url, _) = known.members.remove(id).unwrap_or_default();
                RankedItem {
                    id: id.clone(),
                    name,
                    avatar_url,
                    value: *value,
                    previous: previous.get(id).copied().unwrap_or(0),
                    share: share(*value, total).unwrap_or(0.0),
                    spark: self.curve(&curves, id),
                    deleted: false,
                }
            })
            .collect();
        Ok((total, total_before, items, !known.is_cut_short))
    }

    /// Who the members are, from their profile; a few of those without one
    /// are asked to Discord.
    async fn known(&self, ids: &[&str]) -> Result<Known, DbErr> {
        type Row = (
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            bool,
        );
        if ids.is_empty() {
            return Ok(Known::default());
        }
        let profiles: Vec<Row> = profile::Entity::find()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::GlobalName,
                profile::Column::Username,
                profile::Column::AvatarUrl,
                profile::Column::IsBot,
            ])
            .filter(profile::Column::GuildId.eq(data_server(self.db, self.guild_id).await))
            .filter(profile::Column::UserId.is_in(ids.iter().copied()))
            .into_tuple()
            .all(self.db)
            .await?;
        let members: HashMap<String, Who> = profiles
            .into_iter()
            .map(|(id, shown, account, username, avatar_url, is_bot)| {
                let name = shown.or(account).or(username);
                let picture = avatar_url.map(|address| resized(address, crate::AVATAR_SIZE));
                (id, (name, picture, is_bot))
            })
            .collect();
        let unknown: Vec<&str> = ids
            .iter()
            .copied()
            .filter(|id| !members.contains_key(*id))
            .take(most_asked())
            .collect();
        let mut known = Known {
            members,
            ..Default::default()
        };
        for id in unknown {
            let Ok(asked) = server::member(self.guild_id, id).await else {
                known.is_cut_short = true;
                break;
            };
            let Some(member) = (*asked).as_ref() else {
                known.strangers.push(id.to_string());
                continue;
            };
            let name = Some(member.shown_name().to_string());
            let picture = avatar_of(self.guild_id, member, crate::AVATAR_SIZE);
            let who = (name, picture, member.user.bot);
            known.members.insert(id.to_string(), who);
        }
        Ok(known)
    }

    pub(super) async fn channels(&self) -> Result<Ranked, DbErr> {
        let (now, before) = (
            self.sums(&self.range.keys(), &[By::Channel]),
            self.sums(&self.range.previous_keys(), &[By::Channel]),
        );
        let (now, before) = tokio::try_join!(
            rows::<(String, i64)>(self.db, &now),
            rows::<(String, i64)>(self.db, &before),
        )?;
        let (server, answered) = discord_server(self.guild_id).await;
        let server = (*server).as_ref();
        let (sums, previous) = (folded(server, &now), folded(server, &before));
        let total: i64 = sums.values().sum();
        let mut first: Vec<(&str, i64)> =
            sums.into_iter().filter(|(_, value)| *value > 0).collect();
        first.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        first.truncate(self.listed);

        let kept: HashSet<&str> = first.iter().map(|(id, _)| *id).collect();
        let counted_ids: Vec<&str> = now
            .iter()
            .map(|(id, _)| id.as_str())
            .filter(|id| kept.contains(around(server, id)))
            .collect();
        let of_channel = |id: &str| around(server, id).to_string();
        let curves = self.curves(By::Channel, &counted_ids, of_channel).await?;
        let items = first
            .iter()
            .map(|(id, value)| {
                let channel = server.and_then(|server| server.channel(id));
                RankedItem {
                    id: String::from(*id),
                    name: channel.map(|channel| channel.name.clone()),
                    avatar_url: None,
                    value: *value,
                    previous: previous.get(id).copied().unwrap_or(0),
                    share: share(*value, total).unwrap_or(0.0),
                    spark: self.curve(&curves, id),
                    deleted: channel.is_none(),
                }
            })
            .collect();
        Ok((total, previous.values().sum(), items, answered))
    }
}

/// The sums of the channels, those of their threads with them.
fn folded<'a>(server: Option<&'a Server>, sums: &'a [(String, i64)]) -> HashMap<&'a str, i64> {
    let mut folded: HashMap<&str, i64> = HashMap::new();
    for (id, value) in sums {
        *folded.entry(around(server, id)).or_default() += value;
    }
    folded
}
