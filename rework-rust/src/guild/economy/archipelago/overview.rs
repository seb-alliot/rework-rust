//! `GET /archipelago`: the settings, the last sea and its best explorers.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    enter,
    explored::Explored,
    rules::{IslandKind, Size, Theme},
    settings::{self, Settings},
};
use base_database::data_server::data_server;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_games::{archipelago_discovery as discovery, archipelago_sailor as sailor};
use guild_core::access::InGuild;

const PICTURE: u16 = 256;
const RANKED: u64 = 10;
const DAY_MS: f64 = 86_400_000.0;
/// Before that, a very busy first day would make the estimate wrong.
const ESTIMATED_FROM_DAYS: f64 = 1.0;
const ESTIMATED_FROM_PERCENT: i64 = 5;

#[derive(Serialize)]
struct Overview {
    config: Settings,
    sea: Option<ShownSea>,
    leaderboard: Vec<Ranked>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownSea {
    number: i32,
    name: String,
    size: Size,
    theme: Theme,
    started_at: IsoDate,
    completed_at: Option<IsoDate>,
    percent: i64,
    /// Days left at the pace held so far; `None` when it is too early to tell, or over.
    days_left: Option<i64>,
    islands: Islands,
    lighthouses: Lighthouses,
    sailors: u64,
    krakens: Krakens,
    town: Town,
}

#[derive(Serialize)]
struct Islands {
    found: u64,
    total: usize,
}

#[derive(Serialize)]
struct Lighthouses {
    lit: usize,
    total: usize,
}

#[derive(Serialize)]
struct Krakens {
    beaten: usize,
    total: usize,
}

#[derive(Serialize)]
struct Town {
    stage: usize,
    gifts: i32,
    next: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    user_id: String,
    renown: i32,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let (config, explored) = tokio::try_join!(
        settings::of_server(db, &member.guild_id),
        Explored::last(db, &data_id)
    )?;
    let (sea, leaderboard) = match explored {
        Some(explored) => {
            let ranked = best_explorers(db, &member.guild_id, &explored.row.id);
            let (sea, ranked) = tokio::try_join!(shown(db, &explored), ranked)?;
            (Some(sea), ranked)
        }
        None => (None, Vec::new()),
    };
    let overview = Overview {
        config,
        sea,
        leaderboard,
    };
    Ok(Json(overview).into_response())
}

async fn shown(db: &ADb, explored: &Explored) -> Result<ShownSea, DbErr> {
    let Explored {
        row, sea, krakens, ..
    } = explored;
    let id = row.id.as_str();
    let (found, sailors) = tokio::try_join!(
        search!(discovery::Entity => SeaId eq id).count(db),
        search!(sailor::Entity => SeaId eq id).count(db)
    )?;
    let percent = explored.percent();
    let lighthouses = sea
        .islands
        .iter()
        .filter(|island| island.kind == IslandKind::Lighthouse);
    Ok(ShownSea {
        number: row.number,
        name: sea.name.clone(),
        size: sea.size,
        theme: sea.theme,
        started_at: IsoDate(row.started_at),
        completed_at: row.completed_at.map(IsoDate),
        percent,
        days_left: match row.completed_at {
            Some(_) => None,
            None => days_left(row.started_at, percent),
        },
        islands: Islands {
            found,
            total: sea.islands.len(),
        },
        lighthouses: Lighthouses {
            lit: explored.lit.len(),
            total: lighthouses.count(),
        },
        sailors,
        krakens: Krakens {
            beaten: krakens.iter().filter(|kraken| kraken.left == 0).count(),
            total: krakens.len(),
        },
        town: Town {
            stage: explored.town_stage(),
            gifts: row.town_gifts,
            next: explored.next_town_step(),
        },
    })
}

fn days_left(started_at: NaiveDateTime, percent: i64) -> Option<i64> {
    let sailed = Utc::now().naive_utc() - started_at;
    let days = sailed.num_milliseconds() as f64 / DAY_MS;
    let is_known = days >= ESTIMATED_FROM_DAYS && (ESTIMATED_FROM_PERCENT..100).contains(&percent);
    is_known.then(|| (days * (100 - percent) as f64 / percent as f64).ceil() as i64)
}

/// The first to board comes first among equals.
async fn best_explorers(db: &ADb, guild_id: &str, sea_id: &str) -> Result<Vec<Ranked>, DbErr> {
    let best: Vec<(String, i32)> = search!(sailor::Entity =>
        SeaId eq sea_id, Renown gt 0, desc Renown, asc CreatedAt)
    .limit(RANKED)
    .into_select()
    .select_only()
    .columns([sailor::Column::UserId, sailor::Column::Renown])
    .into_tuple()
    .all(db)
    .await?;
    let ids: Vec<&str> = best.iter().map(|(id, _)| id.as_str()).collect();
    let mut known = identities::of_members(db, guild_id, &ids, PICTURE).await?;
    Ok(best
        .into_iter()
        .map(|(user_id, renown)| {
            let who = known.remove(&user_id);
            let (display_name, avatar_url) = who.map(|who| (who.name, who.avatar_url)).unzip();
            Ranked {
                user_id,
                renown,
                display_name,
                avatar_url: avatar_url.flatten(),
            }
        })
        .collect())
}
