//! What became of those a link brought: what they write, their level, their sanctions,
//! next to the average of the server.
use runique::chrono::TimeDelta;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use sea_query::Func;

use super::{Join, one_decimal, percent};
use base_database::data_server::{data_server, data_server_of};
use entities_progression::member_level as level;
use entities_sanctions::sanction;
use entities_servers::member_profile as profile;

/// The latest arrivals looked at: more would take too long to read.
const MOST_READ: usize = 2000;
const MOST_SHOWN: usize = 5;
/// An account younger than that when it came is a young one.
const YOUNG_DAYS: i64 = 7;
const GHOST_STATUSES: [&str; 4] = ["ACTIVE", "SPECTATOR", "INACTIVE", "NEW"];

/// As the database gives a [`Person`], in the order of its fields.
type Row = (
    String,
    Option<String>,
    Option<String>,
    i32,
    bool,
    Option<String>,
    Option<NaiveDateTime>,
);

struct Person {
    user_id: String,
    user_tag: Option<String>,
    username: Option<String>,
    message_count: i32,
    is_bot: bool,
    ghost_status: Option<String>,
    account_created_at: Option<NaiveDateTime>,
}

impl From<Row> for Person {
    fn from(row: Row) -> Self {
        let (user_id, user_tag, username, message_count, is_bot, ghost_status, created) = row;
        Self {
            user_id,
            user_tag,
            username,
            message_count,
            is_bot,
            ghost_status,
            account_created_at: created,
        }
    }
}

/// `joins` go from the latest to the first.
pub(super) async fn of(db: &ADb, guild_id: &str, joins: &[Join]) -> Result<Value, DbErr> {
    let read = &joins[..joins.len().min(MOST_READ)];
    let is_sampled = read.len() < joins.len();
    let user_ids: HashSet<&str> = read.iter().map(|join| join.user_id.as_str()).collect();
    if user_ids.is_empty() {
        return Ok(of_nobody());
    }
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let data_id = data_server(db, guild_id).await;
    let level_data_id = data_server_of(db, guild_id, level::Entity).await;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let people =
        search!(profile::Entity => GuildId eq data_id.as_str(), UserId in (user_ids.clone()))
            .into_select()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::UserTag,
                profile::Column::Username,
                profile::Column::MessageCount,
                profile::Column::IsBot,
                profile::Column::GhostStatus,
                profile::Column::AccountCreatedAt,
            ])
            .into_tuple::<Row>()
            .all(db);
    let levels =
        search!(level::Entity => GuildId eq level_data_id.as_str(), UserId in (user_ids.clone()))
            .into_select()
            .select_only()
            .column(level::Column::Level)
            .into_tuple::<i32>()
            .all(db);
    let sanctions = sanction::Entity::find()
        .select_only()
        .column(sanction::Column::TargetUserId)
        .column_as(sanction::Column::Id.count(), "given")
        .filter(sanction::Column::GuildId.eq(sanction_data_id))
        .filter(sanction::Column::TargetUserId.is_in(user_ids))
        .group_by(sanction::Column::TargetUserId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let (people, levels, mut sanctions, (usual_messages, usual_level)) = tokio::try_join!(
        people,
        levels,
        sanctions,
        usual(db, &data_id, &level_data_id)
    )?;
    let people: Vec<Person> = people.into_iter().map(Person::from).collect();

    // Who came several times counts from their first arrival, read last.
    let came: HashMap<&str, NaiveDateTime> = read
        .iter()
        .map(|join| (join.user_id.as_str(), join.joined_at))
        .collect();
    let mut ghosts: HashMap<&str, usize> = GHOST_STATUSES
        .into_iter()
        .chain(["UNKNOWN"])
        .map(|status| (status, 0))
        .collect();
    let (mut humans, mut messages, mut young) = (0, 0_i64, 0);
    for person in people.iter().filter(|person| !person.is_bot) {
        humans += 1;
        messages += i64::from(person.message_count);
        let status = person.ghost_status.as_deref().unwrap_or_default();
        let known = GHOST_STATUSES.into_iter().find(|known| *known == status);
        *ghosts.entry(known.unwrap_or("UNKNOWN")).or_default() += 1;
        let age = came
            .get(person.user_id.as_str())
            .zip(person.account_created_at)
            .map(|(came, created)| *came - created);
        young += usize::from(age.is_some_and(|age| age < TimeDelta::days(YOUNG_DAYS)));
    }
    let average =
        |sum: i64, count: usize| (count > 0).then(|| one_decimal(sum as f64 / count as f64));
    let names: HashMap<&str, &str> = people
        .iter()
        .filter_map(|person| {
            let named = [&person.user_tag, &person.username];
            let mut named = named.into_iter().filter_map(Option::as_deref);
            Some((
                person.user_id.as_str(),
                named.find(|name| !name.is_empty())?,
            ))
        })
        .collect();
    sanctions.sort_by_key(|(_, given)| std::cmp::Reverse(*given));
    let top: Vec<Value> = sanctions
        .iter()
        .take(MOST_SHOWN)
        .map(|(user_id, given)| {
            let name = names.get(user_id.as_str()).copied().unwrap_or(user_id);
            json!({ "userId": user_id, "userTag": name, "count": given })
        })
        .collect();
    Ok(json!({
        "analyzed": humans,
        "avgMessages": average(messages, humans),
        "guildAvgMessages": usual_messages.map(one_decimal),
        "avgLevel": average(levels.iter().copied().map(i64::from).sum(), levels.len()),
        "guildAvgLevel": usual_level.map(one_decimal),
        "ghost": ghosts,
        "bots": people.len() - humans,
        "youngAccounts": young,
        "youngAccountsPct": percent(young, humans),
        "sanctionedMembers": sanctions.len(),
        "sanctionsCount": sanctions.iter().map(|(_, given)| given).sum::<i64>(),
        "topSanctioned": top,
        "sampled": is_sampled,
    }))
}

fn of_nobody() -> Value {
    json!({
        "analyzed": 0,
        "avgMessages": null,
        "guildAvgMessages": null,
        "avgLevel": null,
        "guildAvgLevel": null,
        "ghost": { "ACTIVE": 0, "SPECTATOR": 0, "INACTIVE": 0, "NEW": 0, "UNKNOWN": 0 },
        "bots": 0,
        "youngAccounts": 0,
        "youngAccountsPct": null,
        "sanctionedMembers": 0,
        "sanctionsCount": 0,
        "topSanctioned": [],
        "sampled": false,
    })
}

/// The messages and the level of the members of the server, on average.
async fn usual(
    db: &ADb,
    data_id: &str,
    level_data_id: &str,
) -> Result<(Option<f64>, Option<f64>), DbErr> {
    // Here only: its methods would hide those of columns.
    let (messages_read, level_read) = {
        use sea_query::ExprTrait;
        let average = |column| Expr::expr(Func::avg(column)).cast_as("double precision");
        (
            average(Expr::col(profile::Column::MessageCount)),
            average(Expr::col(level::Column::Level)),
        )
    };
    let messages = search!(profile::Entity =>
        GuildId eq data_id, IsBot eq false, GuildLeftAt isnull)
    .into_select()
    .select_only()
    .expr_as(messages_read, "average")
    .into_tuple::<Option<f64>>()
    .one(db);
    let level = search!(level::Entity => GuildId eq level_data_id)
        .into_select()
        .select_only()
        .expr_as(level_read, "average")
        .into_tuple::<Option<f64>>()
        .one(db);
    let (messages, level) = tokio::try_join!(messages, level)?;
    Ok((messages.flatten(), level.flatten()))
}
