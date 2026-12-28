//! How the members would spread over the ladder being set, before it is saved.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::{answer::Tier, ladder_curve::USUAL, texts::TEXTS};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_core::access::Own;
use guild_prestige::ladder_impact;
use tools::{
    answers::route_answers::read_answer,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text_with},
    },
};

const PART: &str = "pages/dashboard/leveling/_prestige_population.html";
/// A tier with a member is seen, however few they are.
const LOWEST_BAR: f64 = 4.0;
/// Up to this many tiers, one place in two is written under them, else one in five.
const FEW_TIERS: usize = 10;

/// `ladder_impact::read`, as this page reads it.
#[derive(Deserialize)]
struct Impact {
    ladder: Vec<Tier>,
    total: i64,
    changed: i64,
    distribution: Vec<i64>,
}

/// What `PART` shows.
#[derive(Serialize)]
struct Population {
    /// Empty for a server where nobody is ranked, or that couldn't be read.
    bars: Vec<Bar>,
    /// How many members would change tier.
    impact: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Bar {
    title: String,
    /// In percent of the highest.
    height: f64,
    /// Its place on the ladder, for some of them.
    place: Option<usize>,
}

/// `GET /prestige/echelle/population`: the fields of the curve are in the query, and
/// one left empty is the usual one.
pub async fn show_population(visit: Visit, request: Page) -> Result<Response, Failure> {
    let field = |name: &str, usual: f64| {
        let written = request.get_query(name).and_then(|sent| sent.parse().ok());
        written
            .filter(|sent: &f64| sent.is_finite())
            .unwrap_or(usual)
    };
    let asked = json!({ "curve": {
        "tierCount": field("ladderTierCount", USUAL.tier_count as f64),
        "baseRp": field("ladderBaseRp", USUAL.base_rp as f64),
        "exponent": field("ladderExponent", USUAL.exponent),
        "divisions": field("ladderDivisions", USUAL.divisions as f64),
    } });
    let impact = read_answer::<Impact>(ladder_impact::read(
        visit.engine(),
        Own(visit.member.clone()),
        asked.to_string().into(),
    ))
    .await
    .filter(|impact| impact.total > 0);
    let shown = Population {
        impact: impact.as_ref().map(Impact::said).unwrap_or_default(),
        bars: impact.as_ref().map(Impact::bars).unwrap_or_default(),
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, PART, None, "population", &shown))
}

impl Impact {
    fn said(&self) -> String {
        let (changed, total) = (number(self.changed), number(self.total));
        text_with(
            "prg_ladder_impact",
            &[("changed", &changed), ("total", &total)],
        )
    }

    fn bars(&self) -> Vec<Bar> {
        let highest = self.distribution.iter().copied().max().unwrap_or(0);
        let count = self.distribution.len();
        let step = if count <= FEW_TIERS { 2 } else { 5 };
        let bar = |(at, members): (usize, &i64)| {
            let place = at + 1;
            let is_written = place == 1 || place == count || place.is_multiple_of(step);
            let name = self.ladder.get(at).map_or("", |tier| tier.name.as_str());
            let share = *members as f64 / Ord::max(highest, 1) as f64 * 100.0;
            Bar {
                title: format!("{name} · {}", number(*members)),
                height: if *members > 0 {
                    share.max(LOWEST_BAR)
                } else {
                    0.0
                },
                place: is_written.then_some(place),
            }
        };
        self.distribution.iter().enumerate().map(bar).collect()
    }
}
