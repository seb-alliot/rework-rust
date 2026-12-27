//! `GET /analytics`: how much the site is visited, and what it brings to
//! the server: visitors, those who click "Join", those who arrive through
//! the site's invitation, and those still there a week later.
mod answers;
mod arrivals;

pub use answers::{
    ListedDevice, ListedReferrer, ListedSource, PreviousVisits, ReportAnswer, ShownVisits,
    VisitFunnel, VisitTotals, VisitsOfDay, VisitsOfPage,
};
use chrono::{Days, NaiveDate, Utc};
use runique::prelude::*;

use super::{SiteMember, forbidden, refused};
use arrivals::arrivals_since;
use base_web::{request::non_empty, response::Failure};
use base_writing::sent_values::leading_number;
use entities_websites::{site_daily_stat as stat, site_visitor as visitor};

/// The days asked for without a number, and the most the statistics keep.
const USUAL_DAYS: i64 = 30;
const MOST_DAYS: i64 = 180;
const MOST_PAGES: usize = 20;
const MOST_REFERRERS: usize = 15;

/// Every visitor of a day, and those who clicked "Join".
const EVERYWHERE: &str = "all";
const JOINED: &str = "join";
const ON_A_PAGE: &str = "path:";

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    days: Option<String>,
}

impl Asked {
    /// What a page of the dashboard asks for.
    pub fn over(days: &str) -> Self {
        Self {
            days: Some(days.to_string()),
        }
    }
}

/// `GET /analytics?days=`: the visits of the last days, next to the same
/// number of days before them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    if !member.view_stats {
        return Err(forbidden());
    }
    let Some(site) = &member.site else {
        return Err(refused(StatusCode::NOT_FOUND, "site_missing"));
    };
    let db = &engine.db;
    let site_id = site.id.as_str();

    let days = asked.days.as_deref().and_then(leading_number);
    let span = days
        .unwrap_or(USUAL_DAYS)
        .clamp(1, MOST_DAYS)
        .unsigned_abs();
    let last_day = Utc::now().date_naive();
    let first_day = last_day - Days::new(span - 1);
    let (from, to) = (first_day.to_string(), last_day.to_string());
    let before_to = (first_day - Days::new(1)).to_string();
    let before_from = (first_day - Days::new(span)).to_string();

    let visitors_in = |scope: &str, from: &str, to: &str| {
        visitor::Entity::find()
            .filter(visitor::Column::SiteId.eq(site_id))
            .filter(visitor::Column::Scope.eq(scope))
            .filter(visitor::Column::DateKey.between(from, to))
    };
    let (stats, by_day, by_page, views_before, visitors_before, clickers, arrivals) = tokio::try_join!(
        stat::Entity::find()
            .select_only()
            .columns([
                stat::Column::DateKey,
                stat::Column::Dimension,
                stat::Column::Key,
                stat::Column::Views,
            ])
            .filter(stat::Column::SiteId.eq(site_id))
            .filter(stat::Column::DateKey.between(from.as_str(), to.as_str()))
            .into_tuple::<(String, String, String, i32)>()
            .all(db),
        visitors_in(EVERYWHERE, &from, &to)
            .select_only()
            .column(visitor::Column::DateKey)
            .column_as(visitor::Column::Id.count(), "count")
            .group_by(visitor::Column::DateKey)
            .into_tuple::<(String, i64)>()
            .all(db),
        visitor::Entity::find()
            .select_only()
            .column(visitor::Column::Scope)
            .column_as(visitor::Column::Id.count(), "count")
            .filter(visitor::Column::SiteId.eq(site_id))
            .filter(visitor::Column::Scope.starts_with(ON_A_PAGE))
            .filter(visitor::Column::DateKey.between(from.as_str(), to.as_str()))
            .group_by(visitor::Column::Scope)
            .into_tuple::<(String, i64)>()
            .all(db),
        stat::Entity::find()
            .select_only()
            .column_as(stat::Column::Views.sum(), "views")
            .filter(stat::Column::SiteId.eq(site_id))
            .filter(stat::Column::Dimension.eq(EVERYWHERE))
            .filter(stat::Column::DateKey.between(before_from.as_str(), before_to.as_str()))
            .into_tuple::<Option<i64>>()
            .one(db),
        visitors_in(EVERYWHERE, &before_from, &before_to).count(db),
        visitors_in(JOINED, &from, &to).count(db),
        arrivals_since(db, site, first_day),
    )?;

    let views = ViewsBy::counted(stats);
    let (daily, totals) = days_of(first_day, span, &views.day, &by_day.into_iter().collect());
    let clicks: i64 = views.join.values().sum();
    let sources = most_first(views.join, usize::MAX)
        .map(|(source, clicks)| ListedSource { source, clicks })
        .collect();
    let report = ShownVisits {
        from,
        to,
        funnel: VisitFunnel {
            visitors: totals.visitors,
            clickers,
            clicks,
            arrivals: arrivals.came,
            eligible: arrivals.eligible,
            retained: arrivals.kept,
            attributable: arrivals.is_known,
            sources,
        },
        totals,
        previous: PreviousVisits {
            views: views_before.flatten().unwrap_or(0),
            visitors: visitors_before,
        },
        daily,
        pages: most_seen(views.page, &by_page),
        referrers: most_first(views.referrer, MOST_REFERRERS)
            .map(|(host, views)| ListedReferrer { host, views })
            .collect(),
        devices: most_first(views.device, usize::MAX)
            .map(|(device, views)| ListedDevice { device, views })
            .collect(),
    };
    Ok(Json(ReportAnswer { report }).into_response())
}

/// The views of the days asked for, by what they are counted under.
#[derive(Default)]
struct ViewsBy {
    day: HashMap<String, i64>,
    page: HashMap<String, i64>,
    referrer: HashMap<String, i64>,
    device: HashMap<String, i64>,
    join: HashMap<String, i64>,
}

impl ViewsBy {
    /// From the day, the dimension, the key and the views of each line.
    fn counted(lines: Vec<(String, String, String, i32)>) -> Self {
        let mut by = Self::default();
        for (date, dimension, key, views) in lines {
            let (counted, under) = match dimension.as_str() {
                JOINED => (&mut by.join, key),
                EVERYWHERE => (&mut by.day, date),
                "path" => (&mut by.page, key),
                "referrer" => (&mut by.referrer, key),
                "device" => (&mut by.device, key),
                _ => continue,
            };
            *counted.entry(under).or_default() += i64::from(views);
        }
        by
    }
}

/// Each day from `first_day`, those without a visit too, and their sum.
fn days_of(
    first_day: NaiveDate,
    span: u64,
    views: &HashMap<String, i64>,
    visitors: &HashMap<String, i64>,
) -> (Vec<VisitsOfDay>, VisitTotals) {
    let mut totals = VisitTotals {
        views: 0,
        visitors: 0,
    };
    let days = (0..span).map(|offset| {
        let date = (first_day + Days::new(offset)).to_string();
        let views = views.get(&date).copied().unwrap_or(0);
        let visitors = visitors.get(&date).copied().unwrap_or(0);
        totals.views += views;
        totals.visitors += visitors;
        VisitsOfDay {
            date,
            views,
            visitors,
        }
    });
    (days.collect(), totals)
}

/// The pages with the most views, next to the visitors counted under each scope.
fn most_seen(views: HashMap<String, i64>, visitors: &[(String, i64)]) -> Vec<VisitsOfPage> {
    let visitors: HashMap<&str, i64> = visitors
        .iter()
        .map(|(scope, count)| (scope.strip_prefix(ON_A_PAGE).unwrap_or(scope), *count))
        .collect();
    most_first(views, MOST_PAGES)
        .map(|(path, views)| VisitsOfPage {
            visitors: visitors.get(path.as_str()).copied().unwrap_or(0),
            path,
            views,
        })
        .collect()
}

/// The `most` highest counts, the highest first; the name settles a tie.
fn most_first(counts: HashMap<String, i64>, most: usize) -> impl Iterator<Item = (String, i64)> {
    let mut counts: Vec<(String, i64)> = counts.into_iter().collect();
    counts.sort_unstable_by(|(a_name, a), (b_name, b)| b.cmp(a).then_with(|| a_name.cmp(b_name)));
    counts.into_iter().take(most)
}
