//! `GET /events/control/{event_id}/matches/{stage}/{round}/{position}`: the dialog
//! where the score of a match is written: the sets won by each, or the score of
//! each set when the tournament asks for it.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{address_of, answer::Match, event_in, read_tournament};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_events::formulaires::MatchScore;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text_with},
};

const DIALOG: &str = "pages/dashboard/moderation/_event_match.html";
const SET: &str = "pages/dashboard/moderation/_event_match_set.html";
const TEXTS: &[&str] = &[
    "common_cancel",
    "common_save",
    "sbx_close",
    "tn_add_set",
    "tn_clear_score",
    "tn_remove_set",
];

/// `components/events/match_dialog.html`.
#[derive(Serialize)]
struct Dialog {
    form: MatchScore,
    /// Where it is sent.
    action: String,
    /// The board, once it is closed.
    board: String,
    title: String,
    subtitle: String,
    first: String,
    second: String,
    score1: i64,
    score2: i64,
    /// The most sets one of them wins.
    need: i64,
    hint: String,
    best_of: i64,
    is_played: bool,
    /// `None` when the tournament doesn't ask for them.
    sets: Option<Vec<Set>>,
    text: &'static Texts,
}

/// The score of a set, in the fields of its number.
#[derive(Serialize)]
struct Set {
    first: String,
    second: String,
    score1: i64,
    score2: i64,
}

impl Set {
    fn of(number: usize, [score1, score2]: [i64; 2]) -> Self {
        let [first, second] = MatchScore::set(number);
        Self {
            first,
            second,
            score1,
            score2,
        }
    }

    /// Those of `played`, or a first one to fill in.
    fn all_of(played: &Match) -> Vec<Self> {
        let sets = played.sets.as_array().into_iter().flatten();
        let mut sets: Vec<Self> = sets
            .enumerate()
            .map(|(number, set)| {
                let score = |side: usize| set.get(side).and_then(Value::as_i64).unwrap_or(0);
                Self::of(number, [score(0), score(1)])
            })
            .collect();
        if sets.is_empty() {
            sets.push(Self::of(0, [0, 0]));
        }
        sets
    }
}

pub async fn open_match(visit: Visit, request: Page) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some(tournament) = read_tournament(&visit, &event_id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let named = |name: &str| request.get_path(name).unwrap_or_default();
    let is_asked = |played: &&Match| {
        played.stage == named("stage")
            && played.round.to_string() == named("round")
            && played.position.to_string() == named("position")
    };
    let mut matches = tournament
        .stages
        .iter()
        .flat_map(|stage| stage.rounds.iter().flatten());
    let Some(played) = matches.find(is_asked).filter(|played| played.is_ready()) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = address_of(visit.guild_id(), &event_id);
    let need = played.best_of / 2 + 1;
    let (best_of, wins) = (played.best_of.to_string(), need.to_string());
    let name = |player: &Option<super::answer::Entrant>| {
        let player = player.as_ref();
        player.map_or_else(String::new, |player| player.name.clone())
    };
    let dialog = Dialog {
        form: request.form(MatchScore::NAME),
        action: format!(
            "{page}/matches/{}/{}/{}",
            played.stage, played.round, played.position
        ),
        board: format!("{page}?tab=board"),
        title: text_with("tn_match_title", &[("number", &played.number.to_string())]),
        subtitle: text_with(
            "tn_match_subtitle",
            &[("bestOf", &best_of), ("need", &wins)],
        ),
        first: name(&played.player1),
        second: name(&played.player2),
        score1: played.score1,
        score2: played.score2,
        need,
        hint: text_with("tn_score_hint", &[("need", &wins)]),
        best_of: played.best_of,
        is_played: played.is_played(),
        sets: tournament.settings.set_detail.then(|| Set::all_of(played)),
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, DIALOG, None, "dialog", &dialog))
}

#[derive(Serialize)]
struct NewSet {
    set: Set,
    text: &'static Texts,
}

/// `GET /events/control/{event_id}/matches/{stage}/{round}/{position}/set`: one more
/// set. Those it has are sent along: the new one comes after them.
pub async fn new_set(Query(written): Query<StrMap>, _visit: Visit, request: Page) -> Response {
    let used = written
        .keys()
        .filter_map(|name| MatchScore::number_in(name));
    let next = used.max().map_or(0, |last| last + 1);
    let set = NewSet {
        set: Set::of(next, [0, 0]),
        text: kept_texts(TEXTS),
    };
    render_page(request, SET, None, "added", &set)
}
