//! `GET /api/admin/analytics/segments`: the servers grouped by size, plan,
//! origin… and how many of each group pay.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};
use std::collections::BTreeMap;

use super::{Admin, Asked, average, percent, text_asked};
use base_web::response::Failure;
use entities_measures::guild_lifecycle::{Column, Entity};
use guild_core::modules::plan::{FREE, PLAN_ON_SALE, PLANS, plan_named};

/// The sizes of a server: their name, and the members they start and end at.
pub(super) const SIZES: [(&str, i32, Option<i32>); 5] = [
    ("0-100", 0, Some(100)),
    ("100-1k", 101, Some(1_000)),
    ("1k-10k", 1_001, Some(10_000)),
    ("10k-100k", 10_001, Some(100_000)),
    ("100k+", 100_001, None),
];
/// What a server is cut by when nothing else is asked.
const USUAL: &str = "size";

fn size_of(members: i32) -> &'static str {
    let size = SIZES
        .into_iter()
        .find(|(_, _, most)| most.is_none_or(|most| members <= most));
    size.map_or("100k+", |(name, ..)| name)
}

/// The column a group reads, and the name of the group without a value.
pub(super) fn column_of(dimension: &str) -> Option<(Column, &'static str)> {
    Some(match dimension {
        "source" => (Column::Source, "inconnu"),
        "origin" => (Column::ActivationOrigin, "inconnu"),
        "kind" => (Column::ServerKind, "inconnu"),
        "instance" => (Column::InstanceId, "principale"),
        "locale" => (Column::Locale, "inconnu"),
        "interval" => (Column::Interval, "aucun"),
        _ => return None,
    })
}

/// Whether a server still pays for a plan that is no longer sold. A size not
/// counted yet accuses nobody.
pub(super) fn is_out_of_tier(plan: &str, members: i32) -> bool {
    members > 0 && ![FREE, "CUSTOM", PLAN_ON_SALE].contains(&plan)
}

struct Server {
    id: String,
    plan: &'static str,
    cents: i64,
    members: i32,
    is_lost: bool,
    group: Option<String>,
}

async fn servers(db: &ADb, column: Option<Column>) -> Result<Vec<Server>, DbErr> {
    type Row = (
        String,
        String,
        i32,
        Option<i32>,
        Option<NaiveDateTime>,
        Option<String>,
    );
    let rows: Vec<Row> = Entity::find()
        .select_only()
        .columns([
            Column::GuildId,
            Column::Plan,
            Column::MrrCents,
            Column::MemberCount,
            Column::ChurnedAt,
        ])
        .column_as(column.unwrap_or(Column::Plan), "group")
        .into_tuple()
        .all(db)
        .await?;
    let servers = rows
        .into_iter()
        .map(|(id, plan, cents, members, lost_at, group)| Server {
            id,
            plan: plan_named(&plan),
            cents: i64::from(cents),
            members: members.unwrap_or(0),
            is_lost: lost_at.is_some(),
            group,
        });
    Ok(servers.collect())
}

#[derive(Default)]
struct Count {
    servers: i64,
    paying: i64,
    cents: i64,
    lost: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub bucket: String,
    pub guilds: i64,
    pub paying: i64,
    pub conversion_rate: f64,
    pub mrr_cents: i64,
    pub arpa_cents: i64,
    pub churned: i64,
    pub churn_rate: f64,
}

/// The groups, the largest first.
fn segments_of(servers: &[Server], dimension: &str) -> Vec<Segment> {
    let unnamed = column_of(dimension).map(|(_, unnamed)| unnamed);
    let mut counts: HashMap<&str, Count> = HashMap::new();
    for server in servers {
        let group = match (dimension, unnamed) {
            ("size", _) => size_of(server.members),
            ("plan", _) => server.plan,
            (_, Some(unnamed)) => server.group.as_deref().unwrap_or(unnamed),
            _ => "global",
        };
        let count = counts.entry(group).or_default();
        count.servers += 1;
        if server.is_lost {
            count.lost += 1;
        } else if server.plan != FREE {
            count.paying += 1;
            count.cents += server.cents;
        }
    }
    let mut segments: Vec<Segment> = counts
        .into_iter()
        .map(|(bucket, count)| Segment {
            bucket: bucket.to_string(),
            guilds: count.servers,
            paying: count.paying,
            conversion_rate: percent(count.paying, count.servers),
            mrr_cents: count.cents,
            arpa_cents: average(count.cents, count.paying),
            churned: count.lost,
            churn_rate: percent(count.lost, count.servers),
        })
        .collect();
    segments.sort_by(|one, other| {
        let larger = other.guilds.cmp(&one.guilds);
        larger.then_with(|| one.bucket.cmp(&other.bucket))
    });
    segments
}

/// What the address asks to cut by, by size for anything unknown.
fn dimension_in(asked: &Asked) -> &str {
    text_asked(asked, "dimension")
        .filter(|dimension| {
            ["global", "plan", USUAL].contains(dimension) || column_of(dimension).is_some()
        })
        .unwrap_or(USUAL)
}

/// The groups alone, for the export.
pub(super) async fn count(db: &ADb, asked: &Asked) -> Result<Vec<Segment>, DbErr> {
    let dimension = dimension_in(asked);
    let column = column_of(dimension).map(|(column, _)| column);
    Ok(segments_of(&servers(db, column).await?, dimension))
}

#[derive(Serialize)]
pub struct ShownSizesByPlan<'a> {
    pub rows: [&'a str; 5],
    pub columns: Vec<&'a str>,
    pub data: BTreeMap<&'a str, BTreeMap<&'a str, Cell>>,
}

/// The servers of a size on a plan.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    count: i64,
    is_out_of_tier: bool,
}

/// How many servers of each size have each plan.
fn sizes_by_plan(servers: &[Server]) -> ShownSizesByPlan<'_> {
    // Pro and Ultimate aren't sold anymore: they only show while a server
    // still has one.
    let columns: Vec<&str> = PLANS
        .into_iter()
        .filter(|plan| {
            !["PRO", "ULTIMATE"].contains(plan) || servers.iter().any(|one| one.plan == *plan)
        })
        .collect();
    let mut cells: HashMap<(&str, &str), Cell> = HashMap::new();
    for server in servers {
        let cell = cells
            .entry((size_of(server.members), server.plan))
            .or_default();
        cell.count += 1;
        cell.is_out_of_tier |= is_out_of_tier(server.plan, server.members);
    }
    let sizes = SIZES.map(|(size, ..)| size);
    let data = sizes
        .into_iter()
        .map(|size| {
            let row = columns.iter().map(|plan| {
                let cell = cells.get(&(size, *plan)).copied();
                (*plan, cell.unwrap_or_default())
            });
            (size, row.collect())
        })
        .collect();
    ShownSizesByPlan {
        rows: sizes,
        columns,
        data,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentsAnswer<'a> {
    pub dimension: &'a str,
    pub segments: &'a [Segment],
    pub distribution: Vec<ShownGroup<'a>>,
    pub out_of_tier_matrix: Vec<OutOfTier<'a>>,
    pub cross_matrix: ShownSizesByPlan<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGroup<'a> {
    bucket: &'a str,
    total_guilds: i64,
    paying_guilds: i64,
    trial_guilds: i64,
    conversion_rate: f64,
    mrr_cents: i64,
    avg_ltv_cents: i64,
}

/// A server still on a plan no longer sold.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutOfTier<'a> {
    guild_id: &'a str,
    guild_name: &'a str,
    member_count: i32,
    current_plan: &'a str,
    recommended_plan: &'a str,
    mrr_cents: i64,
}

/// `?dimension=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let dimension = dimension_in(&asked);
    let column = column_of(dimension).map(|(column, _)| column);
    let servers = servers(&engine.db, column).await?;
    let segments = segments_of(&servers, dimension);
    let distribution = segments.iter().map(|segment| ShownGroup {
        bucket: &segment.bucket,
        total_guilds: segment.guilds,
        paying_guilds: segment.paying,
        trial_guilds: 0,
        conversion_rate: segment.conversion_rate,
        mrr_cents: segment.mrr_cents,
        avg_ltv_cents: segment.arpa_cents,
    });
    let out_of_tier = servers
        .iter()
        .filter(|server| is_out_of_tier(server.plan, server.members))
        .map(|server| OutOfTier {
            guild_id: &server.id,
            guild_name: &server.id,
            member_count: server.members,
            current_plan: server.plan,
            recommended_plan: PLAN_ON_SALE,
            mrr_cents: server.cents,
        });
    Ok(Json(SegmentsAnswer {
        dimension,
        segments: &segments,
        distribution: distribution.collect(),
        out_of_tier_matrix: out_of_tier.collect(),
        cross_matrix: sizes_by_plan(&servers),
    })
    .into_response())
}
