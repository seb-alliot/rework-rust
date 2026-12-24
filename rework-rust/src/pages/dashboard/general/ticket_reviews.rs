//! `/dashboard/{guild_id}/ticket-reviews`: what the members think of the
//! support, for who doesn't have the Tickets page. The Satisfaction tab of the
//! tickets shows the same.
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use crate::common::{format::is_discord_id, response::Failure};
use crate::guild::tickets::satisfaction;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        charts::{Chart, Kind, Plot, Series},
        form_choices::{Select, SelectOption},
        htmx_forms::is_from_htmx,
        measures::{Change, MetricTab, PageTab},
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{query_in, read_answer},
        shown_members::MemberFiles,
        translated_texts::{
            Texts, ago, decimal, number, percent, short_day, text, text_with, texts,
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/general/ticket_reviews.html";
/// What its filters change, for htmx.
const PART: &str = "pages/dashboard/general/_ticket_reviews_content.html";
const PATH: &str = "/ticket-reviews";
/// The reviews of a page.
const PAGE_SIZE: u32 = 15;
const HIGHEST: f64 = 5.0;

pub const TEXTS: &[&str] = &[
    "e1_tickets_err_load_satisfaction",
    "e1_tickets_sat_by_staff",
    "e1_tickets_sat_empty",
    "e1_tickets_sat_no_review",
    "e1_tickets_sat_no_staff_data",
    "nav_ticket_reviews",
    "th_compare_previous",
    "th_period",
    "th_previous_period",
    "tks2_all_time",
    "tks2_avg",
    "tks2_distribution",
    "tks2_empty_desc",
    "tks2_feed_title",
    "tks2_handled_by",
    "tks2_intro",
    "tks2_no_match",
    "tks2_reset",
    "tks2_search_aria",
    "tks2_search_ph",
    "tks2_trend_label",
    "tks2_view_ticket",
];

const PERIODS: [(&str, &str); 3] = [
    ("7", "th_period_7"),
    ("30", "th_period_30"),
    ("90", "th_period_90"),
];
const RATINGS: [(&str, &str); 5] = [
    ("5", "e1_tickets_sat_rating_5"),
    ("4", "e1_tickets_sat_rating_4"),
    ("3", "e1_tickets_sat_rating_3"),
    ("2", "e1_tickets_sat_rating_2"),
    ("1", "e1_tickets_sat_rating_1"),
];
const SORTS: [(&str, &str); 4] = [
    ("newest", "tks2_sort_newest"),
    ("oldest", "tks2_sort_oldest"),
    ("rating_desc", "tks2_sort_best"),
    ("rating_asc", "tks2_sort_worst"),
];

#[derive(Clone, Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    days: String,
    /// `no` hides the period before.
    compare: String,
    metric: String,
    q: String,
    comments: String,
    rating: String,
    staff: String,
    sort: String,
    page: String,
}

/// `/satisfaction`, since the first ticket.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overall {
    global: Totals,
    by_staff: Vec<StaffTotals>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    average_rating: f64,
    total_responses: i64,
    distribution: Vec<Share>,
}

#[derive(Deserialize)]
struct Share {
    rating: i64,
    count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StaffTotals {
    staff_id: String,
    staff: Option<Person>,
    average_rating: f64,
    total_responses: i64,
    comment_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// `/satisfaction/trend`: the period, and the one before.
#[derive(Deserialize)]
struct Trend {
    current: Vec<Day>,
    previous: Vec<Day>,
    summary: Summary,
}

#[derive(Deserialize)]
struct Day {
    date: String,
    #[serde(flatten)]
    period: Period,
}

#[derive(Deserialize)]
struct Summary {
    current: Period,
    previous: Period,
}

/// What was received in a day, or in the whole period.
#[derive(Clone, Copy, Deserialize)]
struct Period {
    count: f64,
    /// `None` without any review.
    average: Option<f64>,
    comments: f64,
}

/// `/satisfaction/reviews`, a page of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    reviews: Vec<Review>,
    total: i64,
    has_more: bool,
}

/// Without its author when the server hides them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    rating: i64,
    comment: Option<String>,
    created_at: DateTime<Utc>,
    ticket_id: String,
    user_id: Option<String>,
    user: Option<Person>,
    staff_id: Option<String>,
    staff: Option<Person>,
}

/// What `components/tickets/reviews.html` shows.
#[derive(Serialize)]
pub struct ReviewsPage {
    periods: Vec<PageTab>,
    comparison: PageTab,
    /// Before any review.
    is_empty: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// The address without any filter.
    here: String,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    average: Rated,
    responses: String,
    shares: Vec<ShareRow>,
    /// `None` when the bot doesn't answer.
    evolution: Option<Evolution>,
    staff: Vec<StaffCard>,
    feed: Feed,
}

/// A rating written, its place out of 100 and its color.
#[derive(Serialize)]
struct Rated {
    value: String,
    percent: f64,
    tone: &'static str,
}

/// How many gave a rating; picking it filters the reviews.
#[derive(Serialize)]
struct ShareRow {
    label: String,
    rating: i64,
    count: String,
    /// Against the most given one.
    percent: f64,
    tone: &'static str,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Evolution {
    metrics: Vec<MetricTab>,
    chart: Chart,
}

#[derive(Serialize)]
struct StaffCard {
    name: String,
    /// Their file, in the tickets for who sees the members.
    file: Option<String>,
    avatar_url: Option<String>,
    detail: String,
    rated: Rated,
    link: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Feed {
    query: String,
    selects: Vec<Select>,
    /// What the form of the filters keeps of the rest of the address.
    kept: Vec<(&'static str, String)>,
    count: String,
    /// The address without the filters, when there are some.
    reset: Option<String>,
    /// `None` when the bot doesn't answer.
    reviews: Option<Vec<ReviewRow>>,
    previous: Option<String>,
    next: Option<String>,
    page: u32,
}

#[derive(Serialize)]
struct ReviewRow {
    rating: i64,
    tone: &'static str,
    label: String,
    author: String,
    author_file: Option<String>,
    avatar_url: Option<String>,
    staff: Option<String>,
    staff_file: Option<String>,
    age: String,
    comment: Option<String>,
    ticket: String,
}

pub async fn ticket_reviews(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, page) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        load(&visit, asked, PATH, None),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "reviews", &page))
}

/// The reviews, at `path`; their authors lead to their file when `files` is
/// given.
pub async fn load(
    visit: &Visit,
    asked: Asked,
    path: &str,
    files: Option<&MemberFiles<'_>>,
) -> ReviewsPage {
    let asked = asked.checked();
    let (trend_path, reviews_path) = (
        format!("/satisfaction/trend?days={}", asked.days),
        asked.reviews_path(),
    );
    let (overall, trend, found) = tokio::join!(
        read_answer::<Overall>(satisfaction::read(visit.engine(), visit.member.clone())),
        read_answer::<Trend>(async {
            satisfaction::read_trend(visit.engine(), visit.member.clone(), query_in(&trend_path)?)
                .await
        }),
        read_answer::<Found>(async {
            satisfaction::read_reviews(
                visit.engine(),
                visit.member.clone(),
                query_in(&reviews_path)?,
            )
            .await
        }),
    );
    let links = Links {
        asked: &asked,
        guild_id: visit.guild_id(),
        path,
        files,
    };
    links.page(overall, trend.as_ref(), found)
}

/// `asked` if it is one of the choices, else `usual`.
fn one_of(asked: &str, choices: &[(&str, &str)], usual: &str) -> String {
    let is_known = choices.iter().any(|(value, _)| *value == asked);
    if is_known { asked } else { usual }.to_string()
}

impl Asked {
    fn checked(self) -> Self {
        Self {
            days: one_of(&self.days, &PERIODS, "30"),
            compare: one_of(&self.compare, &[("no", "")], ""),
            metric: Measure::called(&self.metric).id.to_string(),
            q: self.q.trim().to_string(),
            comments: one_of(&self.comments, &[("with", "")], ""),
            rating: one_of(&self.rating, &RATINGS, ""),
            staff: Some(self.staff)
                .filter(|id| is_discord_id(id))
                .unwrap_or_default(),
            sort: one_of(&self.sort, &SORTS, "newest"),
            page: self.page.parse().unwrap_or(1_u32).max(1).to_string(),
        }
    }

    fn page(&self) -> u32 {
        self.page.parse().unwrap_or(1)
    }

    fn is_filtered(&self) -> bool {
        [&self.q, &self.comments, &self.rating, &self.staff]
            .iter()
            .any(|filter| !filter.is_empty())
    }

    fn reviews_path(&self) -> String {
        let mut path = format!(
            "/satisfaction/reviews?limit={PAGE_SIZE}&offset={}&days={}&sort={}&commentsOnly={}",
            (self.page() - 1).saturating_mul(PAGE_SIZE),
            self.days,
            self.sort,
            !self.comments.is_empty(),
        );
        for (key, value) in [
            ("q", &self.q),
            ("rating", &self.rating),
            ("staffId", &self.staff),
        ] {
            if !value.is_empty() {
                path.push_str(&format!("&{key}={}", urlencoding::encode(value)));
            }
        }
        path
    }
}

/// What is asked, and the addresses that change a part of it.
struct Links<'a> {
    asked: &'a Asked,
    guild_id: &'a str,
    /// The page they are on.
    path: &'a str,
    files: Option<&'a MemberFiles<'a>>,
}

impl Links<'_> {
    /// The address with `change`, back to the first page of the reviews.
    fn with(&self, change: impl FnOnce(&mut Asked)) -> String {
        let mut asked = self.asked.clone();
        asked.page = "1".to_string();
        change(&mut asked);
        let kept: Vec<String> = [
            ("days", &asked.days, "30"),
            ("compare", &asked.compare, ""),
            ("metric", &asked.metric, Measure::ALL[0].id),
            ("q", &asked.q, ""),
            ("comments", &asked.comments, ""),
            ("rating", &asked.rating, ""),
            ("staff", &asked.staff, ""),
            ("sort", &asked.sort, "newest"),
            ("page", &asked.page, "1"),
        ]
        .into_iter()
        .filter(|(_, value, usual)| value != usual)
        .map(|(key, value, _)| format!("{key}={}", urlencoding::encode(value)))
        .collect();
        let page = link_to(self.guild_id, self.path);
        if kept.is_empty() {
            page
        } else {
            format!("{page}?{}", kept.join("&"))
        }
    }

    /// The same, at the list of the reviews.
    fn to_reviews(&self, change: impl FnOnce(&mut Asked)) -> String {
        self.with(change) + "#reviews"
    }

    fn page(
        &self,
        overall: Option<Overall>,
        trend: Option<&Trend>,
        found: Option<Found>,
    ) -> ReviewsPage {
        let is_compared = self.asked.compare.is_empty();
        ReviewsPage {
            periods: PERIODS
                .into_iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: self.with(|asked| asked.days = days.to_string()),
                    active: self.asked.days == days,
                })
                .collect(),
            comparison: PageTab {
                label: text("th_compare_previous"),
                icon: if is_compared {
                    "check-square"
                } else {
                    "square"
                },
                href: self.with(|asked| {
                    asked.compare = if is_compared { "no" } else { "" }.to_string();
                }),
                active: is_compared,
            },
            is_empty: overall.as_ref().is_some_and(|overall| {
                overall.global.total_responses == 0 && overall.by_staff.is_empty()
            }),
            content: overall.map(|overall| Content {
                average: Rated::of(overall.global.average_rating),
                responses: text_with(
                    "e1_tickets_sat_responses",
                    &[("count", &number(overall.global.total_responses))],
                ),
                shares: self.shares(&overall.global.distribution),
                evolution: trend.map(|trend| self.evolution(trend, is_compared)),
                feed: self.feed(&overall.by_staff, found),
                staff: overall
                    .by_staff
                    .into_iter()
                    .map(|staff| self.staff_card(staff))
                    .collect(),
            }),
            here: link_to(self.guild_id, self.path),
            text: texts(TEXTS),
        }
    }

    fn shares(&self, distribution: &[Share]) -> Vec<ShareRow> {
        let most = distribution.iter().map(|share| share.count).max();
        let most = most.unwrap_or_default().max(1) as f64;
        distribution
            .iter()
            .map(|share| {
                let rating = share.rating.to_string();
                let active = self.asked.rating == rating;
                ShareRow {
                    label: name_of_rating(share.rating),
                    rating: share.rating,
                    count: number(share.count),
                    percent: share.count as f64 / most * 100.0,
                    tone: tone_of(share.rating as f64),
                    href: self.to_reviews(|asked| {
                        asked.rating = if active { String::new() } else { rating };
                    }),
                    active,
                }
            })
            .collect()
    }

    fn evolution(&self, trend: &Trend, is_compared: bool) -> Evolution {
        let shown = Measure::called(&self.asked.metric);
        let label = text(shown.label);
        let mut series = vec![Series {
            label: label.clone(),
            kind: Kind::Main,
            values: trend
                .current
                .iter()
                .map(|day| (shown.drawn)(&day.period))
                .collect(),
        }];
        if is_compared {
            series.push(Series {
                label: text("th_previous_period"),
                kind: Kind::Previous,
                values: trend
                    .previous
                    .iter()
                    .take(trend.current.len())
                    .map(|day| (shown.drawn)(&day.period))
                    .collect(),
            });
        }
        Evolution {
            chart: Plot {
                color: shown.color,
                names: trend
                    .current
                    .iter()
                    .map(|day| short_day(&day.date))
                    .collect(),
                series,
                range: None,
                has_bars: !shown.is_average(),
                written: &|value| {
                    if shown.is_average() {
                        out_of_five(value)
                    } else {
                        decimal(value, 0)
                    }
                },
            }
            .draw(),
            metrics: Measure::ALL
                .iter()
                .map(|measure| {
                    let of = |period: &Period| (measure.summed)(period);
                    let (now, before) = (of(&trend.summary.current), of(&trend.summary.previous));
                    let recent: Vec<f64> = trend
                        .current
                        .iter()
                        .map(|day| (measure.drawn)(&day.period).unwrap_or_default())
                        .collect();
                    MetricTab {
                        change: now
                            .zip(before)
                            .filter(|_| is_compared)
                            .map(|(now, before)| Change::since(now, before)),
                        href: self.with(|asked| asked.metric = measure.id.to_string()),
                        active: measure.id == shown.id,
                        ..MetricTab::new(
                            text(measure.label),
                            now.map_or_else(|| "—".to_string(), measure.written),
                            &recent,
                            measure.color,
                        )
                    }
                })
                .collect(),
        }
    }

    fn staff_card(&self, staff: StaffTotals) -> StaffCard {
        let active = self.asked.staff == staff.staff_id;
        let count = |name, count| text_with(name, &[("count", &number(count))]);
        StaffCard {
            name: name_of(staff.staff.as_ref(), &staff.staff_id),
            file: self.file_of(&staff.staff_id),
            avatar_url: staff.staff.and_then(|person| person.avatar_url),
            detail: format!(
                "{} · {}",
                count("e1_tickets_sat_reviews_count", staff.total_responses),
                count("e1_tickets_sat_comments_count", staff.comment_count)
            ),
            rated: Rated::of(staff.average_rating),
            link: text(if active {
                "tks2_staff_filter_off"
            } else {
                "tks2_see_reviews"
            }),
            href: self.to_reviews(|asked| {
                asked.staff = if active {
                    String::new()
                } else {
                    staff.staff_id
                };
            }),
            active,
        }
    }

    fn feed(&self, staff: &[StaffTotals], found: Option<Found>) -> Feed {
        let asked = self.asked;
        let page = asked.page();
        let total = found.as_ref().map_or(0, |found| found.total);
        let has_more = found.as_ref().is_some_and(|found| found.has_more);
        let other_page = |page: u32| self.to_reviews(|asked| asked.page = page.to_string());
        Feed {
            query: asked.q.clone(),
            selects: self.selects(staff),
            kept: vec![
                ("days", asked.days.clone()),
                ("compare", asked.compare.clone()),
                ("metric", asked.metric.clone()),
            ],
            count: text_with("e1_tickets_sat_reviews_count", &[("count", &number(total))]),
            reset: asked.is_filtered().then(|| {
                self.to_reviews(|asked| {
                    for filter in [
                        &mut asked.q,
                        &mut asked.comments,
                        &mut asked.rating,
                        &mut asked.staff,
                    ] {
                        filter.clear();
                    }
                })
            }),
            reviews: found.map(|found| {
                found
                    .reviews
                    .into_iter()
                    .map(|review| ReviewRow::of(review, self))
                    .collect()
            }),
            previous: (page > 1).then(|| other_page(page - 1)),
            next: has_more.then(|| other_page(page + 1)),
            page,
        }
    }

    fn file_of(&self, id: &str) -> Option<String> {
        self.files?.show(id, None, None).file
    }

    fn selects(&self, staff: &[StaffTotals]) -> Vec<Select> {
        let option = |value: &str, label: String, picked: &str| SelectOption {
            value: value.to_string(),
            label,
            picked: value == picked,
        };
        let asked = self.asked;
        let ratings = RATINGS.iter().map(|(rating, label)| {
            let label = format!("{rating} / 5 · {}", text(label));
            option(rating, label, &asked.rating)
        });
        let people = staff.iter().map(|staff| {
            let name = name_of(staff.staff.as_ref(), &staff.staff_id);
            option(&staff.staff_id, name, &asked.staff)
        });
        vec![
            Select {
                name: "comments",
                label: text("tks2_filter_aria"),
                options: vec![
                    option("", text("tks2_filter_all"), &asked.comments),
                    option("with", text("tks2_with_comment"), &asked.comments),
                ],
            },
            Select {
                name: "rating",
                label: text("tks2_rating_aria"),
                options: std::iter::once(option("", text("tks2_rating_all"), &asked.rating))
                    .chain(ratings)
                    .collect(),
            },
            Select {
                name: "staff",
                label: text("tks2_staff_aria"),
                options: std::iter::once(option("", text("tks2_staff_all"), &asked.staff))
                    .chain(people)
                    .collect(),
            },
            Select {
                name: "sort",
                label: text("tks2_sort_aria"),
                options: SORTS
                    .iter()
                    .map(|(sort, label)| option(sort, text(label), &asked.sort))
                    .collect(),
            },
        ]
    }
}

/// A figure of the period, and its curve.
struct Measure {
    id: &'static str,
    label: &'static str,
    color: &'static str,
    drawn: fn(&Period) -> Option<f64>,
    summed: fn(&Period) -> Option<f64>,
    written: fn(f64) -> String,
}

impl Measure {
    const ALL: [Self; 3] = [
        Self {
            id: "average",
            label: "tks2_avg",
            color: "var(--series-5)",
            drawn: |period| period.average,
            summed: |period| period.average,
            written: out_of_five,
        },
        Self {
            id: "count",
            label: "tks2_responses",
            color: "var(--series-1)",
            drawn: |period| Some(period.count),
            summed: |period| Some(period.count),
            written: |count| decimal(count, 0),
        },
        Self {
            id: "comments",
            label: "tks2_with_comment",
            color: "var(--series-3)",
            drawn: |period| Some(period.comments),
            // The share of the reviews that say something.
            summed: |period| (period.count > 0.0).then(|| period.comments / period.count * 100.0),
            written: |share| percent(share, 1),
        },
    ];

    /// The one called `id`, else the average.
    fn called(id: &str) -> &'static Self {
        const MEASURES: &[Measure] = &Measure::ALL;
        MEASURES
            .iter()
            .find(|measure| measure.id == id)
            .unwrap_or(&MEASURES[0])
    }

    fn is_average(&self) -> bool {
        self.id == Self::ALL[0].id
    }
}

impl Rated {
    fn of(rating: f64) -> Self {
        Self {
            value: decimal(rating, 1),
            percent: (rating / HIGHEST * 100.0).clamp(0.0, 100.0),
            tone: tone_of(rating),
        }
    }
}

impl ReviewRow {
    fn of(review: Review, links: &Links) -> Self {
        Self {
            author_file: review.user_id.as_deref().and_then(|id| links.file_of(id)),
            staff_file: review.staff_id.as_deref().and_then(|id| links.file_of(id)),
            rating: review.rating,
            tone: tone_of(review.rating as f64),
            label: name_of_rating(review.rating),
            author: match &review.user_id {
                Some(id) => name_of(review.user.as_ref(), id),
                None => text("e1_tickets_anonymous"),
            },
            avatar_url: review.user.and_then(|person| person.avatar_url),
            staff: review
                .staff_id
                .map(|id| name_of(review.staff.as_ref(), &id)),
            age: ago(&review.created_at),
            comment: review.comment.filter(|comment| !comment.is_empty()),
            ticket: link_to(
                links.guild_id,
                &format!("/tickets?ticket={}", urlencoding::encode(&review.ticket_id)),
            ),
        }
    }
}

/// `4,3/5`.
fn out_of_five(rating: f64) -> String {
    format!("{}/5", decimal(rating, 1))
}

fn tone_of(rating: f64) -> &'static str {
    if rating >= 4.5 {
        "success"
    } else if rating >= 3.5 {
        "primary"
    } else if rating >= 2.5 {
        "warning"
    } else {
        "danger"
    }
}

fn name_of_rating(rating: i64) -> String {
    let rating = rating.to_string();
    RATINGS
        .iter()
        .find(|(value, _)| *value == rating)
        .map(|(_, label)| text(label))
        .unwrap_or_default()
}

fn name_of(person: Option<&Person>, id: &str) -> String {
    person
        .and_then(|person| person.display_name.as_ref().or(person.username.as_ref()))
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| text_with("e1_tickets_sat_user_fallback", &[("userId", id)]))
}
