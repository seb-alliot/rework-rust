//! `GET /analytics/reaction-roles/stats`: the roles taken and given back with
//! the buttons of the role menus, day by day and role by role.
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::periods::{Range, ShownRange, day_of_key, days_between, each_day, key},
};
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_community_life::reaction_role_menu as menu;
use entities_measures::reaction_role_daily_stat as stat;
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 300;
const MOST_ROWS: u64 = 200_000;

#[derive(Serialize)]
pub struct ShownMenuClicks<'a> {
    pub range: ShownRange,
    pub totals: Totals,
    pub daily: Vec<DayOfClicks>,
    pub roles: Vec<ShownRole<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub added: i64,
    pub removed: i64,
    pub net: i64,
    pub previous_added: i64,
    pub previous_removed: i64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOfClicks {
    pub date_key: String,
    pub added: i64,
    pub removed: i64,
    pub previous_added: i64,
    pub previous_removed: i64,
}

/// A role of a menu. The names are `null` once the menu or the role is
/// deleted: the clicks still count.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRole<'a> {
    pub menu_id: &'a str,
    pub role_id: &'a str,
    pub added: i64,
    pub removed: i64,
    pub net: i64,
    pub previous_added: i64,
    pub spark: &'a [i64],
    pub menu_title: Option<&'a str>,
    pub role_name: Option<&'a str>,
    pub role_color: Option<String>,
    /// How many members have it now.
    pub holders: Option<i64>,
}

/// The day, the menu, the role, how many took it and gave it back.
type Clicks = (String, String, String, i32, i32);

struct OfRole {
    menu_id: String,
    role_id: String,
    added: i64,
    removed: i64,
    previous_added: i64,
    spark: Vec<i64>,
}

/// `GET /analytics/reaction-roles/stats`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:reaction-roles:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (now, before) = tokio::try_join!(
            clicks(db, guild_id, range.keys()),
            clicks(db, guild_id, range.previous_keys()),
        )?;
        let (daily, roles) = summed_up(&range, now, before);

        let menu_ids: HashSet<&str> = roles.iter().map(|role| role.menu_id.as_str()).collect();
        let titles: HashMap<String, String> = if menu_ids.is_empty() {
            HashMap::new()
        } else {
            search!(menu::Entity => GuildId eq guild_id, Id in (menu_ids))
                .into_select()
                .select_only()
                .columns([menu::Column::Id, menu::Column::Title])
                .into_tuple::<(String, String)>()
                .all(db)
                .await?
                .into_iter()
                .collect()
        };
        let ((server, answered), sizes) =
            tokio::join!(discord_server(guild_id), server::ask_role_sizes(guild_id));
        let server = (*server).as_ref();
        let sum = |read: fn(&DayOfClicks) -> i64| daily.iter().map(read).sum::<i64>();
        let (added, removed) = (sum(|day| day.added), sum(|day| day.removed));
        let shown = ShownMenuClicks {
            range: range.shown(),
            totals: Totals {
                added,
                removed,
                net: added - removed,
                previous_added: sum(|day| day.previous_added),
                previous_removed: sum(|day| day.previous_removed),
            },
            roles: roles
                .iter()
                .map(|clicked| {
                    let role = server.and_then(|server| {
                        server.roles.iter().find(|role| role.id == clicked.role_id)
                    });
                    let color = role.map(|role| role.color).filter(|color| *color != 0);
                    ShownRole {
                        menu_id: &clicked.menu_id,
                        role_id: &clicked.role_id,
                        added: clicked.added,
                        removed: clicked.removed,
                        net: clicked.added - clicked.removed,
                        previous_added: clicked.previous_added,
                        spark: &clicked.spark,
                        menu_title: titles.get(&clicked.menu_id).map(String::as_str),
                        role_name: role.map(|role| role.name.as_str()),
                        role_color: color.map(|color| format!("#{color:06x}")),
                        holders: role.and_then(|role| {
                            let sizes = sizes.as_ref().ok()?;
                            Some(sizes.get(&role.id).copied().unwrap_or(0))
                        }),
                    }
                })
                .collect(),
            daily,
        };
        kept_if(&shown, answered && sizes.is_ok())
    })
    .await
}

async fn clicks(
    db: &ADb,
    guild_id: &str,
    (first, last): (String, String),
) -> Result<Vec<Clicks>, DbErr> {
    search!(stat::Entity => GuildId eq guild_id, DateKey gte first, DateKey lte last)
        .into_select()
        .select_only()
        .columns([
            stat::Column::DateKey,
            stat::Column::MenuId,
            stat::Column::RoleId,
            stat::Column::Added,
            stat::Column::Removed,
        ])
        .limit(MOST_ROWS)
        .into_tuple()
        .all(db)
        .await
}

/// The clicks by day and by role, the roles taken the most first.
fn summed_up(
    range: &Range,
    now: Vec<Clicks>,
    before: Vec<Clicks>,
) -> (Vec<DayOfClicks>, Vec<OfRole>) {
    let mut daily: Vec<DayOfClicks> = each_day(range.start, range.end)
        .into_iter()
        .map(|day| DayOfClicks {
            date_key: key(day),
            ..Default::default()
        })
        .collect();
    let place = |day: &str, first: NaiveDate| {
        usize::try_from(days_between(first, day_of_key(day)?) - 1).ok()
    };
    let mut roles: Vec<OfRole> = Vec::new();
    let mut place_of: HashMap<(String, String), usize> = HashMap::new();
    for (day, menu_id, role_id, added, removed) in now {
        let (added, removed) = (i64::from(added), i64::from(removed));
        let known = place_of.entry((menu_id.clone(), role_id.clone()));
        let role = *known.or_insert_with(|| {
            roles.push(OfRole {
                menu_id,
                role_id,
                added: 0,
                removed: 0,
                previous_added: 0,
                spark: vec![0; daily.len()],
            });
            roles.len() - 1
        });
        let role = &mut roles[role];
        role.added += added;
        role.removed += removed;
        let day = place(&day, range.start);
        if let Some(point) = day.and_then(|day| role.spark.get_mut(day)) {
            *point += added;
        }
        if let Some(day) = day.and_then(|day| daily.get_mut(day)) {
            day.added += added;
            day.removed += removed;
        }
    }
    for (day, menu_id, role_id, added, removed) in before {
        if let Some(role) = place_of.get(&(menu_id, role_id)) {
            roles[*role].previous_added += i64::from(added);
        }
        let day = place(&day, range.previous_start);
        if let Some(day) = day.and_then(|day| daily.get_mut(day)) {
            day.previous_added += i64::from(added);
            day.previous_removed += i64::from(removed);
        }
    }
    roles.sort_by_key(|role| std::cmp::Reverse(role.added));
    (daily, roles)
}
