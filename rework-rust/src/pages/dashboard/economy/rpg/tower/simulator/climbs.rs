//! What the simulated climbs gave, drawn under the form that asked for them.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value},
        *,
    },
};

use crate::tower::{
    overview::{Card, CardLine, Killer, Tile},
    texts::TEXTS,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::render_page;
use tools::{
    forms::htmx_places::in_place_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, decimal, number, text, text_with},
    },
};

const CLIMBS: &str = "pages/dashboard/economy/_rpg_tower_climbs.html";
const REFUSED: &str = "pages/dashboard/economy/_rpg_tower_climbs_refused.html";
const REFUSED_PLACE: &str = "#tower-simulation-refused";

/// As `guild_rpg::tower::simulator` tells them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Climbs {
    average_floor: f64,
    median_floor: f64,
    best_floor: i64,
    average_rooms: f64,
    average_shards: f64,
    deaths_by_floor: Vec<Deaths>,
    top_killers: Vec<Killer>,
    #[serde(default)]
    cards: Vec<Card>,
    /// The climbs stopped before their end.
    #[serde(default)]
    capped: i64,
}

#[derive(Deserialize)]
struct Deaths {
    floor: i64,
    deaths: i64,
}

#[derive(Serialize)]
struct ShownClimbs<'a> {
    figures: Vec<Tile>,
    floors: Vec<FloorLine>,
    killers: &'a [Killer],
    cards: Vec<CardLine>,
    /// Empty when all of them went to their end.
    capped: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct FloorLine {
    name: String,
    deaths: String,
    /// Out of 100, beside the deadliest floor.
    share: f64,
}

impl Climbs {
    fn figures(&self, currency: &str) -> Vec<Tile> {
        let mut shards = Tile::of(
            "eco_tower_sim_shards",
            decimal(self.average_shards, 1),
            "diamond",
        );
        shards.label = text_with("eco_tower_sim_shards", &[("currency", currency)]);
        vec![
            Tile::of(
                "eco_tower_sim_average",
                decimal(self.average_floor, 1),
                "bar-chart",
            ),
            Tile::of(
                "eco_tower_sim_median",
                decimal(self.median_floor, 1),
                "bar-chart-2",
            ),
            Tile::of("eco_tower_sim_best", number(self.best_floor), "crown"),
            Tile::of(
                "eco_tower_sim_rooms",
                decimal(self.average_rooms, 1),
                "map-pin",
            ),
            shards,
        ]
    }

    fn floors(&self) -> Vec<FloorLine> {
        let deaths = self.deaths_by_floor.iter().map(|floor| floor.deaths);
        let worst = Ord::max(deaths.max().unwrap_or_default(), 1);
        let line = |floor: &Deaths| FloorLine {
            name: text_with(
                "eco_tower_milestone_floor",
                &[("floor", &floor.floor.to_string())],
            ),
            deaths: number(floor.deaths),
            share: floor.deaths as f64 / worst as f64 * 100.0,
        };
        self.deaths_by_floor.iter().map(line).collect()
    }
}

/// `climbs`: what the route answered. `currency`: the name of what the climbs earn.
pub fn draw(request: Page, climbs: Result<Value, Failure>, currency: &str) -> Response {
    let read = climbs.and_then(|climbs| {
        serde_json::from_value::<Climbs>(climbs)
            .map_err(|_| Failure::refused(StatusCode::BAD_GATEWAY, &text("eco_tower_sim_failed")))
    });
    let climbs = match read {
        Ok(climbs) => climbs,
        Err(failure) => return say_why(request, &failure),
    };
    let capped = climbs.capped.to_string();
    let shown = ShownClimbs {
        figures: climbs.figures(currency),
        floors: climbs.floors(),
        killers: &climbs.top_killers,
        cards: climbs.cards.iter().map(Card::line).collect(),
        capped: if climbs.capped > 0 {
            text_with("eco_tower_sim_capped", &[("count", &capped)])
        } else {
            String::new()
        },
        text: kept_texts(TEXTS),
    };
    render_page(request, CLIMBS, None, "climbs", &shown)
}

/// Above the climbs played before, which stay.
fn say_why(request: Page, failure: &Failure) -> Response {
    let why = match failure {
        Failure::Refused(_, said) => said.get("error").and_then(Value::as_str),
        _ => None,
    };
    let why = why.map_or_else(|| text("eco_tower_sim_failed"), str::to_owned);
    in_place_of(
        REFUSED_PLACE,
        render_page(request, REFUSED, None, "why", &why),
    )
}
