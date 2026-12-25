//! `GET /api/admin/analytics/funnel/onboarding`: on which screen of the setup
//! servers stop.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Expr, extension::postgres::PgExpr};

use super::{Admin, Asked, Period, median, percent, text_asked};
use base::common::web::response::Failure;
use entities_measures::{acquisition_event as event, guild_lifecycle as lifecycle};

/// The screens a server goes through today, in order, with what it must have
/// come for to see it (`ONBOARDING_FUNNEL_STEPS`).
const SCREENS: [(&str, Option<&str>); 20] = [
    ("kind", None),
    ("migration-bots", None),
    ("migration-findings", None),
    ("tracks", None),
    ("theme", None),
    ("tickets", Some("tickets")),
    ("map-access", None),
    ("structure", Some("structure")),
    ("moderation", Some("moderation")),
    ("logs", Some("logs")),
    ("staff", Some("staff")),
    ("greeting", Some("greeting")),
    ("rules", Some("rules")),
    ("levels", Some("levels")),
    ("economy", Some("economy")),
    ("economy-shop", Some("economy")),
    ("animation", Some("animation")),
    ("animation-drops", Some("animation")),
    ("mcp", Some("mcp")),
    ("checkout", None),
];
/// Screens only a server already in place sees.
const OF_EXISTING: [&str; 3] = ["kind", "migration-bots", "migration-findings"];

/// The screen a former one is counted under: it took over what was asked
/// there (`ONBOARDING_MERGED_STEPS`).
fn current(screen: &str) -> &str {
    match screen {
        "welcome" | "identity" => "tracks",
        "map-staff" | "map-tickets" | "map-welcome" | "map-stats" | "map-text" | "map-fun"
        | "map-voice" => "map-access",
        "recap" => "checkout",
        screen => screen,
    }
}

/// How the setup of a server went.
struct Setup {
    kind: Option<String>,
    tracks: Vec<String>,
    is_completed: bool,
    last: Option<String>,
    seen: Value,
    seconds: Option<i32>,
}

impl Setup {
    fn is_offered(&self, screen: &str, track: Option<&str>) -> bool {
        if OF_EXISTING.contains(&screen) {
            return self.kind.as_deref() == Some("existing");
        }
        track.is_none_or(|track| {
            self.tracks.is_empty() || self.tracks.iter().any(|known| known == track)
        })
    }

    fn has_seen(&self, screen: &str) -> bool {
        let seen = self.seen.as_object();
        seen.is_some_and(|seen| seen.keys().any(|seen| current(seen) == screen))
    }

    fn stopped_at(&self, screen: &str) -> bool {
        let last = self.last.as_deref().map(current);
        !self.is_completed && last == Some(screen)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub step: &'static str,
    pub eligible: i64,
    pub reached: i64,
    pub drop_off_count: i64,
    pub drop_off_rate: f64,
    pub backtracks: i64,
    /// Never measured: the setup only tells when a screen is reached.
    pub median_duration_seconds: Option<i64>,
}

pub(super) struct Funnel {
    pub screens: Vec<Screen>,
    setups: Vec<Setup>,
}

pub(super) async fn count(db: &ADb, asked: &Asked) -> Result<Funnel, Failure> {
    let period = Period::asked(asked)?;
    type Row = (
        Option<String>,
        Option<Vec<String>>,
        Option<NaiveDateTime>,
        Option<String>,
        Option<Value>,
        Option<i32>,
    );
    let mut setups = lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::ServerKind,
            lifecycle::Column::Tracks,
            lifecycle::Column::OnboardingCompletedAt,
            lifecycle::Column::OnboardingLastStep,
            lifecycle::Column::OnboardingSteps,
            lifecycle::Column::OnboardingSeconds,
        ])
        .filter(lifecycle::Column::OnboardingStartedAt.between(period.from, period.to));
    if let Some(kind) = text_asked(asked, "serverKind") {
        setups = setups.filter(lifecycle::Column::ServerKind.eq(kind));
    }
    if let Some(track) = text_asked(asked, "track") {
        let has_track = Expr::col(lifecycle::Column::Tracks).contains(vec![track.to_string()]);
        setups = setups.filter(has_track);
    }
    let setups = setups.into_tuple::<Row>().all(db);
    let left = || Expr::col(event::Column::Metadata).cast_json_field("from");
    let backs = event::Entity::find()
        .select_only()
        .expr_as(left(), "left")
        .column_as(event::Column::Id.count(), "times")
        .filter(event::Column::Step.eq("onboarding_back"))
        .filter(event::Column::OccurredAt.between(period.from, period.to))
        .group_by(event::Column::Metadata)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let (setups, backs) = tokio::try_join!(setups, backs)?;

    let mut backtracks: HashMap<&str, i64> = HashMap::new();
    for (left, times) in &backs {
        if let Some(left) = left.as_deref() {
            *backtracks.entry(current(left)).or_default() += times;
        }
    }
    let setups: Vec<Setup> = setups
        .into_iter()
        .map(|(kind, tracks, completed_at, last, seen, seconds)| Setup {
            kind,
            tracks: tracks.unwrap_or_default(),
            is_completed: completed_at.is_some(),
            last,
            seen: seen.unwrap_or_default(),
            seconds,
        })
        .collect();
    let screens = SCREENS
        .into_iter()
        .map(|(screen, track)| {
            let (mut eligible, mut reached, mut stopped) = (0, 0, 0);
            for setup in setups
                .iter()
                .filter(|setup| setup.is_offered(screen, track))
            {
                eligible += 1;
                reached += i64::from(setup.has_seen(screen));
                stopped += i64::from(setup.stopped_at(screen));
            }
            Screen {
                step: screen,
                eligible,
                reached,
                drop_off_count: stopped,
                drop_off_rate: percent(stopped, eligible),
                backtracks: backtracks.get(screen).copied().unwrap_or(0),
                median_duration_seconds: None,
            }
        })
        .collect();
    Ok(Funnel { screens, setups })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedStop<'a> {
    pub step: &'a str,
    pub count: i64,
    pub drop_off_rate: f64,
}

/// `?from=&to=&serverKind=&track=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let Funnel { screens, setups } = count(&engine.db, &asked).await?;
    let started = setups.len();
    let completed = setups.iter().filter(|setup| setup.is_completed).count();
    let abandoned = setups
        .iter()
        .filter(|setup| !setup.is_completed && setup.last.is_some())
        .count();
    let lengths = setups.iter().filter_map(|setup| setup.seconds);
    let length = median(
        lengths
            .filter(|length| *length > 0)
            .map(i64::from)
            .collect(),
    );
    let stops: Vec<_> = screens
        .iter()
        .map(|screen| ListedStop {
            step: screen.step,
            count: screen.drop_off_count,
            drop_off_rate: screen.drop_off_rate,
        })
        .collect();
    Ok(Json(json!({
        "steps": screens,
        "stepDropOffs": stops,
        "totalStarted": started,
        "totalCompleted": completed,
        "totalAbandoned": abandoned,
        "completionRate": percent(completed as i64, started as i64),
        "medianDurationSeconds": length,
        "medianTotalDurationSeconds": length,
        "byServerKind": {},
        "byTrack": {},
    }))
    .into_response())
}
