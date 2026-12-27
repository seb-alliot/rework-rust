//! `GET /api/admin/analytics/funnel/onboarding`: on which screen of the setup
//! servers stop.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Expr, extension::postgres::PgExpr};

use super::{Admin, Asked, Period, Unmeasured, median, percent, text_asked};
use base_web::response::Failure;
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

/// The screens a server saw, a former one counted under its current name.
fn screens_seen(kept: Option<&Value>) -> [bool; SCREENS.len()] {
    let mut seen = [false; SCREENS.len()];
    for kept in kept
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|kept| kept.keys())
    {
        let kept = current(kept);
        if let Some(place) = SCREENS.iter().position(|(screen, _)| *screen == kept) {
            seen[place] = true;
        }
    }
    seen
}

/// How the setup of a server went.
struct Setup {
    kind: Option<String>,
    tracks: Vec<String>,
    is_completed: bool,
    last: Option<String>,
    /// Whether each of the `SCREENS` was seen.
    seen: [bool; SCREENS.len()],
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
    // The last comma matters: alone and without it, `range` does not compile.
    let mut setups = search!(
        lifecycle::Entity => OnboardingStartedAt range (period.from, period.to),
    )
    .into_select()
    .select_only()
    .columns([
        lifecycle::Column::ServerKind,
        lifecycle::Column::Tracks,
        lifecycle::Column::OnboardingCompletedAt,
        lifecycle::Column::OnboardingLastStep,
        lifecycle::Column::OnboardingSteps,
        lifecycle::Column::OnboardingSeconds,
    ]);
    if let Some(kind) = text_asked(asked, "serverKind") {
        setups = setups.filter(lifecycle::Column::ServerKind.eq(kind));
    }
    if let Some(track) = text_asked(asked, "track") {
        let has_track = Expr::col(lifecycle::Column::Tracks).contains(vec![track.to_string()]);
        setups = setups.filter(has_track);
    }
    let setups = setups.into_tuple::<Row>().all(db);
    let left = Expr::col(event::Column::Metadata).cast_json_field("from");
    let backs = search!(
        event::Entity =>
        Step eq "onboarding_back",
        OccurredAt range (period.from, period.to)
    )
    .into_select()
    .select_only()
    .expr_as(left, "left")
    .column_as(event::Column::Id.count(), "times")
    // By its name in the reading: PostgreSQL compares no `json` column.
    .group_by(Expr::col("left"))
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
            seen: screens_seen(seen.as_ref()),
            seconds,
        })
        .collect();
    let screens = SCREENS
        .into_iter()
        .enumerate()
        .map(|(place, (screen, track))| {
            let (mut eligible, mut reached, mut stopped) = (0, 0, 0);
            for setup in setups
                .iter()
                .filter(|setup| setup.is_offered(screen, track))
            {
                eligible += 1;
                reached += i64::from(setup.seen[place]);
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SetupsAnswer<'a> {
    steps: &'a [Screen],
    step_drop_offs: Vec<ListedStop<'a>>,
    total_started: usize,
    total_completed: usize,
    total_abandoned: usize,
    completion_rate: f64,
    median_duration_seconds: Option<i64>,
    median_total_duration_seconds: Option<i64>,
    by_server_kind: Unmeasured,
    by_track: Unmeasured,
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
    let answer = SetupsAnswer {
        steps: &screens,
        step_drop_offs: stops,
        total_started: started,
        total_completed: completed,
        total_abandoned: abandoned,
        completion_rate: percent(completed as i64, started as i64),
        median_duration_seconds: length,
        median_total_duration_seconds: length,
        by_server_kind: Unmeasured {},
        by_track: Unmeasured {},
    };
    Ok(Json(answer).into_response())
}
