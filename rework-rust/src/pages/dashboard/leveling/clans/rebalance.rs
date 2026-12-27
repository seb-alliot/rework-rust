//! Members moved towards the smaller clans. The bot works out the plan, which the
//! window shows; only the plan that is shown is ever launched.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value},
        *,
    },
};

use super::{
    PATH, Tab,
    writes::{LIVE_PARTS, show_page_again},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_clans::formulaires::Rebalancing;
use tools::{
    answers::refusal_texts,
    forms::htmx_forms::{is_from_htmx, refused, why_refused},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

const PLAN: &str = "pages/dashboard/leveling/_clan_rebalance_plan.html";
const ERROR: &str = "pages/dashboard/leveling/_clan_rebalance_error.html";
const LARGEST_SEED: u32 = 2_147_483_647;
/// Why members can't move, and their texts.
const REASONS: [(&str, &str); 6] = [
    ("leader", "clan_rebalance_excl_leader"),
    ("open_bet", "clan_rebalance_excl_open_bet"),
    ("protected", "clan_rebalance_excl_protected"),
    ("excluded", "clan_rebalance_excl_manual"),
    ("split_accounts", "clan_rebalance_excl_split"),
    ("multi_clan", "clan_rebalance_excl_multi"),
];

/// What the bot worked out.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    /// Whose points judge the members; none during the very first one.
    reference_season: Option<i64>,
    default_target_size: i64,
    mode: String,
    clans: Vec<Size>,
    moves: Vec<Mover>,
    #[serde(default)]
    excluded_members: Vec<Mover>,
    #[serde(default)]
    exclusion_counts: serde_json::Map<String, Value>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Size {
    id: String,
    name: String,
    before: i64,
    after: i64,
    is_target: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mover {
    key: String,
    #[serde(default)]
    user_ids: Vec<String>,
    display_name: String,
    avatar_url: Option<String>,
    clan_id: String,
    basis: String,
    points: f64,
    presence_days: f64,
    /// None for a member kept where they are.
    to_clan_id: Option<String>,
}

/// What `components/clans/rebalance.html` shows under the settings.
#[derive(Serialize)]
struct PlanPart {
    seed: i64,
    /// The members kept where they are, by hand.
    excluded: Vec<String>,
    error: String,
    plan: Option<PlanShown>,
    word: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct PlanShown {
    default_size: i64,
    basis: String,
    sizes: Vec<Size>,
    /// `Chef de clan : 3`.
    left_out: Vec<String>,
    heading: String,
    moves: Vec<MoveRow>,
    kept: Vec<Kept>,
    check: String,
    asks_word: String,
}

#[derive(Serialize)]
struct MoveRow {
    key: String,
    /// `member:from:to`, as `Rebalancing::moves` reads it.
    sent: String,
    name: String,
    avatar: Option<String>,
    /// Empty for a member with one account.
    accounts: String,
    from: String,
    to: String,
    points: String,
    basis: String,
}

#[derive(Serialize)]
struct Kept {
    key: String,
    name: String,
}

#[derive(Serialize)]
struct ErrorPart {
    error: String,
}

/// `POST /clans/rebalance/preview`: the plan these settings give.
pub async fn preview(visit: Visit, request: Page) -> Result<Response, Failure> {
    let here = Tab::Clans.address(visit.guild_id());
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let form = request.form::<Rebalancing>(Rebalancing::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let seed = form.seed().unwrap_or_else(new_seed);
    let worked_out = if form.has_targets() {
        let path = format!("{PATH}/rebalance/preview");
        let options = form.options(seed);
        let answer = visit.send_to_bot(Method::POST, &path, &options);
        match answer.await {
            Ok(plan) => from_value::<Plan>(plan).map_err(|cause| {
                tracing::warn!(%cause, "plan de rééquilibrage des clans illisible");
                text("clan_rebalance_err_preview")
            }),
            Err(refusal) => Err(refusal_texts::refusal_text(refusal)),
        }
    } else {
        Err(text("clan_rebalance_err_no_target"))
    };
    let (plan, error) = match worked_out {
        Ok(plan) => (Some(shown_plan(plan)), String::new()),
        Err(why) => (None, why),
    };
    let part = PlanPart {
        seed,
        excluded: form.excluded(),
        error,
        plan,
        word: text("clan_rebalance_confirm_word"),
        text: kept_texts(super::texts::TEXTS),
    };
    Ok(render_page(request, PLAN, None, "rebalance", &part))
}

/// `POST /clans/rebalance/launch`: has the bot make the moves of the plan shown.
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = Tab::Clans.address(visit.guild_id());
    let form = request.form::<Rebalancing>(Rebalancing::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let mut body = form.options(form.seed().unwrap_or_default());
    body["moves"] = Value::Array(form.moves());
    let path = format!("{PATH}/rebalance");
    let answer = match visit.send_to_bot(Method::POST, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) if is_from_htmx(&request.headers) => {
            let error = refusal_texts::refusal_text(refusal);
            let part = render_page(request, ERROR, None, "rebalance", &ErrorPart { error });
            return Ok(place_part_in(part, "#clan-rebalance-error"));
        }
        Err(refusal) => {
            let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
            return Ok(refused(&request, failure, &here).await);
        }
    };
    let said = answer["message"].as_str().unwrap_or_default().to_string();
    let parts =
        show_page_again(&engine, &visit, request, Tab::Clans, LIVE_PARTS, Some(said)).await?;
    Ok(place_part_in(parts, "#clan-list"))
}

/// `part` goes there, instead of in the place of the plan.
fn place_part_in(mut part: Response, place: &'static str) -> Response {
    part.headers_mut()
        .insert("hx-retarget", HeaderValue::from_static(place));
    part
}

/// The same draw gives the same list again; drawn by the system.
fn new_seed() -> i64 {
    let mut drawn = [0u8; 4];
    match getrandom::fill(&mut drawn) {
        Ok(()) => i64::from(u32::from_le_bytes(drawn) % LARGEST_SEED),
        Err(_) => 0,
    }
}

fn shown_plan(plan: Plan) -> PlanShown {
    let season = plan.reference_season.map(|season| season.to_string());
    let basis = match &season {
        _ if plan.mode == "random" => text("clan_rebalance_reference_random"),
        Some(season) => text_with("clan_rebalance_reference_previous", &[("season", season)]),
        None => text("clan_rebalance_reference_current"),
    };
    let season = season.unwrap_or_default();
    let name_of = |id: &str| {
        let clan = plan.clans.iter().find(|clan| clan.id == id);
        clan.map_or_else(|| "?".to_string(), |clan| clan.name.clone())
    };
    let count = plan.moves.len().to_string();
    let moves = plan
        .moves
        .into_iter()
        .map(|mover| {
            let to = mover.to_clan_id.as_deref().unwrap_or_default();
            MoveRow {
                sent: format!("{}:{}:{to}", mover.key, mover.clan_id),
                name: mover.display_name,
                avatar: mover.avatar_url,
                accounts: if mover.user_ids.len() > 1 {
                    let count = mover.user_ids.len().to_string();
                    text_with("clan_rebalance_linked_accounts", &[("count", &count)])
                } else {
                    String::new()
                },
                from: name_of(&mover.clan_id),
                to: name_of(to),
                points: text_with(
                    "clan_rebalance_points",
                    &[
                        ("points", &number(mover.points.round() as i64)),
                        ("days", &mover.presence_days.to_string()),
                    ],
                ),
                basis: match mover.basis.as_str() {
                    "previous" => {
                        text_with("clan_rebalance_basis_previous", &[("season", &season)])
                    }
                    "current" => text("clan_rebalance_basis_current"),
                    _ => text("clan_rebalance_basis_none"),
                },
                key: mover.key,
            }
        })
        .collect();
    let word = text("clan_rebalance_confirm_word");
    PlanShown {
        default_size: plan.default_target_size,
        basis,
        left_out: plan
            .exclusion_counts
            .into_iter()
            .map(|(reason, count)| {
                let known = REASONS.iter().find(|(name, _)| *name == reason);
                let said = known.map_or(reason, |(_, said)| text(said));
                format!("{said} : {count}")
            })
            .collect(),
        heading: text_with("clan_rebalance_moves_heading", &[("count", &count)]),
        moves,
        kept: plan
            .excluded_members
            .into_iter()
            .map(|member| Kept {
                key: member.key,
                name: member.display_name,
            })
            .collect(),
        check: text_with("clan_rebalance_confirm_desc", &[("count", &count)]),
        asks_word: text_with("clan_type_to_confirm_label", &[("word", &word)]),
        sizes: plan.clans,
    }
}
