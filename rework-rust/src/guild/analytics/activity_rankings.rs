//! `GET /analytics/activity/rankings`: the members or the channels with the
//! most messages or voice, each with its small curve.
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{body::Body, http},
    prelude::*,
    utils::aliases::ADb,
};
use sea_query::{ExprTrait, Order, SelectStatement};

use super::{
    Asked,
    counters::{By, Counter, Metric, rows},
    discord_server, enter_to_read, kept_or_read,
    periods::{Range, day_of_key, days_between, text_asked, whole},
    scope::Scope,
    share, small_curve,
};
use crate::{
    bot::relay::forward_to_bot,
    common::response::Failure,
    discord::{
        identities::{avatar_of, most_asked, resized},
        server,
    },
    entities::member_profile as profile,
    guild::{access::InGuild, network::data_server},
};

const USUAL_LISTED: i64 = 10;
const MOST_LISTED: i64 = 500;
/// More members are read than shown: the bots and the unknown are taken out
/// afterwards.
const READ_AHEAD: u64 = 50;
const KEPT_SECONDS: u64 = 120;

/// What is ranked, over which days.
struct Ranking<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    range: &'a Range,
    scope: &'a Scope,
    counter: Counter,
    listed: usize,
}

/// `GET /analytics/activity/rankings?dimension=&metric=&limit=&includeBots=`.
/// Filtered by role, tag or tenure, it is the bot's to answer.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    if scope.is_by_group {
        return Ok(forward_to_bot(request).await);
    }
    let metric = Metric::asked(&asked);
    let of_channels = text_asked(&asked, "dimension") == Some("channels");
    let dimension = if of_channels { "channels" } else { "members" };
    let limit = text_asked(&asked, "limit")
        .and_then(whole)
        .filter(|limit| *limit != 0)
        .unwrap_or(USUAL_LISTED);
    let with_bots = text_asked(&asked, "includeBots") == Some("1");

    let cache_key = format!(
        "guild:{guild_id}:analytics:rankings:{}:{}:{dimension}:{limit}:{}",
        scope.cache_key(&range),
        metric.name(),
        if with_bots { "b" } else { "" }
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let counter = if of_channels {
            Counter::of_channels(metric, &scope)
        } else {
            Counter::of_members(metric, &scope)
        };
        let is_counted = counter.is_some();
        let (total, before, items, is_whole) = match counter {
            Some(counter) => {
                let ranking = Ranking {
                    db,
                    guild_id,
                    range: &range,
                    scope: &scope,
                    counter,
                    listed: usize::try_from(limit.clamp(1, MOST_LISTED)).unwrap_or(1),
                };
                if of_channels {
                    ranking.channels().await?
                } else {
                    ranking.members(with_bots).await?
                }
            }
            None => (0, 0, Vec::new(), true),
        };
        let read = json!({
            "available": is_counted,
            "metric": metric.name(),
            "dimension": dimension,
            "total": total,
            "prevTotal": before,
            "items": items,
        });
        Ok((read, is_whole && scope.is_certain))
    })
    .await
}

/// The name, the picture and whether it is a bot.
type Who = (Option<String>, Option<String>, bool);
/// The total, the one before, the list, and whether Discord answered.
type Ranked = (i64, i64, Vec<Value>, bool);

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

    async fn members(&self, with_bots: bool) -> Result<Ranked, DbErr> {
        let mut first = self.sums(&self.range.keys(), &[By::Member]);
        first
            .and_having(self.counter.sum().gt(0))
            .order_by_expr(self.counter.sum(), Order::Desc)
            .order_by_expr(Expr::col(By::Member.column()), Order::Asc)
            .limit(self.listed as u64 + READ_AHEAD);
        let first: Vec<(String, i64)> = rows(self.db, &first).await?;
        let ids: Vec<&str> = first.iter().map(|(id, _)| id.as_str()).collect();
        let known = self.known(&ids).await?;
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
                let (name, avatar_url) = match known.members.get(id) {
                    Some((name, avatar_url, _)) => (name.as_ref(), avatar_url.as_ref()),
                    None => (None, None),
                };
                json!({
                    "id": id,
                    "name": name,
                    "avatarUrl": avatar_url,
                    "value": value,
                    "previous": previous.get(id).unwrap_or(&0),
                    "share": share(*value, total).unwrap_or(0.0),
                    "spark": self.curve(&curves, id),
                })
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
                let picture = avatar_url.map(|address| resized(address, super::AVATAR_SIZE));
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
            let picture = avatar_of(self.guild_id, member, super::AVATAR_SIZE);
            let who = (name, picture, member.user.bot);
            known.members.insert(id.to_string(), who);
        }
        Ok(known)
    }

    async fn channels(&self) -> Result<Ranked, DbErr> {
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
        // A thread counts for its channel.
        let around = |id: &str| -> String {
            server
                .map_or(id, |server| server.channel_around(id))
                .to_string()
        };
        let folded = |sums: &[(String, i64)]| {
            let mut folded: HashMap<String, i64> = HashMap::new();
            for (id, value) in sums {
                *folded.entry(around(id)).or_default() += value;
            }
            folded
        };
        let (sums, previous) = (folded(&now), folded(&before));
        let total: i64 = sums.values().sum();
        let mut first: Vec<(String, i64)> =
            sums.into_iter().filter(|(_, value)| *value > 0).collect();
        first.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        first.truncate(self.listed);

        let counted_ids: Vec<&str> = now
            .iter()
            .map(|(id, _)| id.as_str())
            .filter(|id| first.iter().any(|(kept, _)| *kept == around(id)))
            .collect();
        let curves = self.curves(By::Channel, &counted_ids, &around).await?;
        let items = first
            .iter()
            .map(|(id, value)| {
                let channel = server.and_then(|server| server.channel(id));
                let mut item = json!({
                    "id": id,
                    "name": channel.map(|channel| &channel.name),
                    "avatarUrl": null,
                    "value": value,
                    "previous": previous.get(id).unwrap_or(&0),
                    "share": share(*value, total).unwrap_or(0.0),
                    "spark": self.curve(&curves, id),
                });
                if channel.is_none() {
                    item["deleted"] = true.into();
                }
                item
            })
            .collect();
        Ok((total, previous.values().sum(), items, answered))
    }
}
