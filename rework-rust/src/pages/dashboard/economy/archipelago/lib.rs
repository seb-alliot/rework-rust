//! `/dashboard/{guild_id}/archipelago`, as `Archipelago.svelte`: the sea the server
//! explores together, its settings and the doubloons of the members. `guild_economy` reads
//! and writes them; the bot paints the ground of the map and closes the sea.
mod chart;
mod page_texts;
mod purse;
mod routes;
mod sea;
mod writes;

pub use routes::routes;

use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use chart::Chart;
use dashboard_frame::{
    layout::{
        page_frame::{self, Overview},
        page_module::PageModule,
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_economy::archipelago::overview;
use page_texts::TEXTS;
use sea::{Answer, Explorer, ShownSea};
use tools::{
    answers::route_answers::read_answer,
    forms::{
        form_choices::{Choice, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    page::page_links::link_to,
    writing::translated_texts::{Texts, number, text, text_with, texts},
};

const TEMPLATE: &str = "pages/dashboard/economy/archipelago.html";

/// The sea and its explorers: alone once the sea is closed.
const SEA: &str = "pages/dashboard/economy/_archipelago_sea.html";

/// What closes the sea: alone once the settings are saved.
const CLOSING: &str = "pages/dashboard/economy/_archipelago_closing.html";

const PATH: &str = "/archipelago";
const MODULE: &str = "archipelago";

/// The sizes a sea can have, as the bot names them, and their texts.
const SIZES: [(&str, &str, &str); 3] = [
    ("SMALL", "arcp_size_small", "arcp_size_small_desc"),
    ("MEDIUM", "arcp_size_medium", "arcp_size_medium_desc"),
    ("LARGE", "arcp_size_large", "arcp_size_large_desc"),
];

/// What the bot plays with.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    sea_size: String,
    announce_channel_id: Option<String>,
}

#[derive(Serialize)]
struct SettingsForm {
    sizes: Vec<ChoiceCard>,
    size: String,
    channels: Vec<Choice>,
    /// Empty for the channel the members play in.
    channel: String,
}

/// What `pages/dashboard/economy/archipelago.html` and its part show.
#[derive(Serialize)]
struct ArchipelagoPage {
    is_off: bool,
    module: PageModule,
    address: String,
    may_manage: bool,
    /// `None` when they can't be read.
    settings: Option<SettingsForm>,
    sea: Option<ShownSea>,
    /// Asked before the sea is closed.
    question: String,
    chart: Option<Chart>,
    explorers: Vec<Explorer>,
    most_doubloons: i64,
    amount_hint: String,
    /// Whether htmx takes the sea alone.
    is_part: bool,
    text: Texts,
}

pub async fn archipelago(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (shell, answer, chart, channels, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_overview(&visit),
        Chart::ask(&visit, true),
        server_choices::writable_channels(&visit),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let may_manage = state.may_configure(MODULE) || manages(&visit);
    let mut page =
        ArchipelagoPage::of(&visit, &state, answer, channels.unwrap_or_default(), &zone?);
    page.may_manage = may_manage;
    page.chart = Some(chart.liftable(may_manage));
    Ok(render_page(request, TEMPLATE, Some(&shell), MODULE, &page))
}

async fn read_overview(visit: &Visit) -> Option<Answer> {
    read_answer(overview::read(visit.engine(), visit.member.clone())).await
}

fn manages(visit: &Visit) -> bool {
    visit.member.access.can_manage_settings()
}

impl ArchipelagoPage {
    fn of(
        visit: &Visit,
        state: &Overview,
        answer: Option<Answer>,
        channels: Vec<Choice>,
        zone: &Tz,
    ) -> Self {
        let id = visit.guild_id();
        let mut page = Self {
            is_off: state.is_off(MODULE),
            module: PageModule::of(state, id, MODULE, PATH),
            address: link_to(id, PATH),
            may_manage: false,
            settings: None,
            sea: None,
            question: String::new(),
            chart: None,
            explorers: Vec::new(),
            most_doubloons: purse::MOST,
            amount_hint: text_with("arcp_purse_amount_hint", &[("max", &number(purse::MOST))]),
            is_part: false,
            text: texts(TEXTS),
        };
        let Some(answer) = answer else {
            return page;
        };
        if let Some(sea) = &answer.sea {
            page.question = sea.closing_question(answer.config.announce_channel_id.is_some());
            page.sea = Some(sea.shown(zone));
            page.explorers = answer.leaderboard.into_iter().map(Explorer::from).collect();
        }
        page.settings = Some(SettingsForm::of(answer.config, channels));
        page
    }
}

impl SettingsForm {
    fn of(config: Config, channels: Vec<Choice>) -> Self {
        Self {
            sizes: SIZES
                .map(|(value, name, hint)| ChoiceCard {
                    value,
                    label: text(name),
                    hints: vec![text(hint)],
                })
                .into(),
            size: config.sea_size,
            channels: with_missing_choices(channels, &[&config.announce_channel_id], "#"),
            channel: config.announce_channel_id.unwrap_or_default(),
        }
    }
}
