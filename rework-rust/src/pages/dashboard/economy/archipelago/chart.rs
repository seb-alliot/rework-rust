//! The map of the sea, and what lives on it: `components/archipelago/chart.html`.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{MODULE, PATH, manages, page_texts::TEXTS};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use guild_economy::archipelago::chart::{self as shown_sea, Asked};
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::translated_texts::{Texts, texts},
};

const CHART: &str = "pages/dashboard/economy/_archipelago_chart.html";
const LIFE: &str = "pages/dashboard/economy/_archipelago_life.html";

#[derive(Serialize)]
pub(super) struct Chart {
    is_foggy: bool,
    address: String,
    /// The same without the fog, or with it; empty for who can't lift it.
    other: String,
    image: String,
    /// `None` when it can't be read, or no sea was opened.
    life: Option<Value>,
}

/// What the two parts show.
#[derive(Serialize)]
struct ChartPart {
    chart: Chart,
    text: Texts,
}

impl Chart {
    pub(super) async fn ask(visit: &Visit, is_foggy: bool) -> Self {
        let id = visit.guild_id();
        let asking = |is_foggy: bool| if is_foggy { "" } else { "?fog=off" };
        let at =
            |path: &str, is_foggy: bool| link_to(id, &format!("{PATH}/{path}{}", asking(is_foggy)));
        let fog = asking(is_foggy);
        let asked = Asked {
            fog: if is_foggy { "" } else { "off" }.to_string(),
        };
        let member = visit.member.clone();
        let life = shown_sea::read(visit.engine(), member, Query(asked));
        let mut life = read_answer::<Value>(life).await.filter(Value::is_object);
        if let Some(life) = &mut life {
            life["address"] = at("life", is_foggy).into();
        }
        Self {
            is_foggy,
            address: at("chart", is_foggy),
            other: at("chart", !is_foggy),
            image: format!("/api/dashboard/guilds/{id}{PATH}/chart.webp{fog}"),
            life,
        }
    }

    pub(super) fn liftable(mut self, may_lift: bool) -> Self {
        if !may_lift {
            self.other.clear();
        }
        self
    }
}

/// `GET /archipelago/chart`: the map drawn again, with the fog or without it.
pub async fn whole_chart(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    asked: Result<Query<Asked>, QueryRejection>,
    request: Page,
) -> Result<Response, Failure> {
    let (state, chart) = tokio::join!(
        page_frame::load_state(&engine, &visit.member),
        Chart::ask(&visit, is_foggy(asked)),
    );
    let Some(state) = state? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let may_lift = state.may_configure(MODULE) || manages(&visit);
    Ok(shown(request, CHART, chart.liftable(may_lift)))
}

/// `GET /archipelago/life`: where the boats are now. When they can't be read, those of
/// the page stay.
pub async fn life_alone(
    visit: Visit,
    asked: Result<Query<Asked>, QueryRejection>,
    request: Page,
) -> Response {
    let chart = Chart::ask(&visit, is_foggy(asked)).await;
    if chart.life.is_none() {
        return StatusCode::NO_CONTENT.into_response();
    }
    shown(request, LIFE, chart)
}

fn is_foggy(asked: Result<Query<Asked>, QueryRejection>) -> bool {
    asked.map_or(true, |Query(asked)| asked.fog != "off")
}

fn shown(request: Page, template: &str, chart: Chart) -> Response {
    let part = ChartPart {
        chart,
        text: texts(TEXTS),
    };
    render_page(request, template, None, MODULE, &part)
}
