//! `GET /api/admin/analytics/funnel`: how many visitors reach each step, from
//! Kotbo's website to a first payment, and where they come from.
use std::collections::BTreeMap;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{JoinType, RelationDef};

use super::{Admin, Asked, Period, compares, median, percent, seconds_between};
use base::common::{
    web::{response::Failure, sent_values::cut_text},
    writing::format::iso_date,
};
use entities_measures::{acquisition_event as event, guild_lifecycle as lifecycle};

const VISITED: &str = "site_visit";
const CLICKED: &str = "invite_clicked";
const JOINED: &str = "bot_joined";
const OPENED: &str = "dashboard_first_open";
const SET_UP: &str = "onboarding_completed";
const PAID: &str = "first_payment";

const STEPS: [(&str, &str); 10] = [
    (VISITED, "Visite du site"),
    ("pricing_viewed", "Consultation des tarifs"),
    (CLICKED, "Clic d'invitation"),
    ("invite_redirected", "Redirection d'invitation"),
    (JOINED, "Installation du bot"),
    (OPENED, "Premier accès dashboard"),
    ("onboarding_started", "Démarrage configuration"),
    (SET_UP, "Configuration terminée"),
    ("checkout_started", "Session de paiement ouverte"),
    (PAID, "Premier paiement encaissé"),
];

const LONGEST_CONTENT: usize = 64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step: &'static str,
    pub label: &'static str,
    name: &'static str,
    pub count: i64,
    pub conversion_previous: f64,
    conversion_from_prev: f64,
    pub conversion_top: f64,
    conversion_from_first: f64,
    pub median_duration_seconds: Option<i64>,
}

/// What came from a place: visits or clicks, installations and payments.
#[derive(Default)]
struct Reached {
    first: i64,
    joins: i64,
    paid: i64,
}

impl Reached {
    fn add(&mut self, step: &str, first: &str, count: i64) {
        match step {
            JOINED => self.joins += count,
            PAID => self.paid += count,
            _ if step == first => self.first += count,
            _ => {}
        }
    }
}

#[derive(Default)]
struct Counts {
    by_step: HashMap<String, i64>,
    by_source: BTreeMap<String, Reached>,
    by_content: BTreeMap<String, Reached>,
    medians: HashMap<&'static str, Option<i64>>,
}

/// The button of the website a click came from: the one at the end of the page
/// counts with its twin at the head (`normalizeInviteContent`).
fn button(content: Option<String>) -> Option<String> {
    let content = content?.trim().to_lowercase();
    let content = cut_text(&content, LONGEST_CONTENT);
    let content = content.strip_suffix("-final").unwrap_or(content);
    (!content.is_empty()).then(|| content.to_string())
}

async fn count(db: &ADb, from: NaiveDateTime, to: NaiveDateTime) -> Result<Counts, DbErr> {
    // An installation or a payment rarely says where it comes from: its server
    // does. One reading, counted by the database, gives both.
    let to_server: RelationDef = event::Entity::belongs_to(lifecycle::Entity)
        .from(event::Column::GuildId)
        .to(lifecycle::Column::GuildId)
        .into();
    type Group = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        i64,
    );
    let events = event::Entity::find()
        .select_only()
        .columns([
            event::Column::Step,
            event::Column::Source,
            event::Column::Content,
        ])
        .column_as(lifecycle::Column::Source, "server_source")
        .column_as(lifecycle::Column::Content, "server_content")
        .column_as(event::Column::Id.count(), "events")
        .join(JoinType::LeftJoin, to_server)
        .filter(event::Column::OccurredAt.between(from, to))
        .group_by(event::Column::Step)
        .group_by(event::Column::Source)
        .group_by(event::Column::Content)
        .group_by(lifecycle::Column::Source)
        .group_by(lifecycle::Column::Content)
        .into_tuple::<Group>()
        .all(db);
    type Journey = (
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<i32>,
        Option<NaiveDateTime>,
        Option<NaiveDateTime>,
    );
    let journeys = lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::InvitedAt,
            lifecycle::Column::DashboardFirstOpenedAt,
            lifecycle::Column::OnboardingSeconds,
            lifecycle::Column::CheckoutStartedAt,
            lifecycle::Column::FirstPaidAt,
        ])
        .filter(lifecycle::Column::InvitedAt.between(from, to))
        .into_tuple::<Journey>()
        .all(db);
    let (events, journeys) = tokio::try_join!(events, journeys)?;

    let mut counts = Counts::default();
    for (step, source, content, server_source, server_content, events) in events {
        let is_of_server = step == JOINED || step == PAID;
        let or_of_server = |own: Option<String>, of_server: Option<String>| {
            own.or(of_server.filter(|_| is_of_server))
        };
        let source = or_of_server(source, server_source);
        if let Some(source) = source.filter(|source| !source.is_empty()) {
            let reached = counts.by_source.entry(source).or_default();
            reached.add(&step, VISITED, events);
        }
        if (is_of_server || step == CLICKED)
            && let Some(button) = button(or_of_server(content, server_content))
        {
            let reached = counts.by_content.entry(button).or_default();
            reached.add(&step, CLICKED, events);
        }
        *counts.by_step.entry(step).or_default() += events;
    }

    let (mut opened, mut set_up, mut paid) = (Vec::new(), Vec::new(), Vec::new());
    for (invited_at, opened_at, seconds, checkout_at, paid_at) in journeys {
        opened.extend(opened_at.map(|opened_at| seconds_between(invited_at, opened_at)));
        set_up.extend(seconds.filter(|seconds| *seconds > 0).map(i64::from));
        if let (Some(checkout_at), Some(paid_at)) = (checkout_at, paid_at) {
            paid.push(seconds_between(checkout_at, paid_at));
        }
    }
    counts.medians = HashMap::from([
        (OPENED, median(opened)),
        (SET_UP, median(set_up)),
        (PAID, median(paid)),
    ]);
    Ok(counts)
}

impl Counts {
    fn steps(&self) -> Vec<Step> {
        let count = |step: &str| self.by_step.get(step).copied().unwrap_or(0);
        // Without a visit measured, the installations are the top.
        let top = [count(VISITED), count(JOINED), 1];
        let top = top.into_iter().find(|top| *top > 0).unwrap_or(1);
        let mut previous = top;
        STEPS
            .into_iter()
            .enumerate()
            .map(|(at, (step, label))| {
                let reached = count(step);
                let of_previous = if at == 0 {
                    100.0
                } else {
                    percent(reached, previous)
                };
                let of_top = percent(reached, top);
                // A step nobody was measured at isn't compared with.
                if reached > 0 {
                    previous = reached;
                }
                Step {
                    step,
                    label,
                    name: label,
                    count: reached,
                    conversion_previous: of_previous,
                    conversion_from_prev: of_previous,
                    conversion_top: of_top,
                    conversion_from_first: of_top,
                    median_duration_seconds: self.medians.get(step).copied().flatten(),
                }
            })
            .collect()
    }
}

/// The places visitors come from, in a list and by name; `first` is what is
/// counted there before an installation.
fn places(
    places: &BTreeMap<String, Reached>,
    place: &str,
    first: &str,
) -> (Vec<Value>, serde_json::Map<String, Value>) {
    let list = places.iter().map(|(name, reached)| {
        json!({
            place: name,
            first: reached.first,
            "joins": reached.joins,
            "paid": reached.paid,
            "conversionRate": percent(reached.paid, reached.joins),
        })
    });
    let by_name = places.iter().map(|(name, reached)| {
        let counts = json!({
            first: reached.first,
            "joins": reached.joins,
            "paid": reached.paid,
        });
        (name.clone(), counts)
    });
    (list.collect(), by_name.collect())
}

/// The steps alone, for the export.
pub(super) async fn steps(db: &ADb, asked: &Asked) -> Result<Vec<Step>, Failure> {
    let period = Period::asked(asked)?;
    Ok(count(db, period.from, period.to).await?.steps())
}

/// `?from=&to=&compare=previous`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let period = Period::asked(&asked)?;
    let previous = async {
        if !compares(&asked) {
            return Ok(None);
        }
        let counts = count(db, period.previous_from, period.from).await?;
        Ok::<_, DbErr>(Some(counts))
    };
    let (counts, previous) = tokio::try_join!(count(db, period.from, period.to), previous)?;

    let (by_source, sources) = places(&counts.by_source, "source", "visits");
    let (by_content, contents) = places(&counts.by_content, "content", "clicks");
    let mut answer = json!({
        "range": {
            "from": iso_date(&period.from),
            "to": iso_date(&period.to),
            "isRealtime": period.is_live,
        },
        "steps": counts.steps(),
        "bySource": by_source,
        "byContent": by_content,
        "sources": sources,
        "contents": contents,
        "campaigns": {},
    });
    if let Some(previous) = previous {
        answer["comparison"] = json!({ "steps": previous.steps() });
    }
    Ok(Json(answer).into_response())
}
