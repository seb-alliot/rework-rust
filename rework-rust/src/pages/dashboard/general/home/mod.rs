//! `/dashboard/{guild_id}`: the home page of a server.
mod activity_card;
mod key_figures;
mod todo_list;

use chrono::{Datelike, Timelike};
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, counted, text, text_with, texts},
    },
};
use crate::{common::response::Failure, guild::preferences};
use activity_card::{Activity, ActivityCard, Measure, Period};
use key_figures::{Analytics, Figure, Health, Widgets, figures};
use todo_list::{HomeTasks, PutAside, Todo};

const TEMPLATE: &str = "pages/dashboard/general/home.html";

const TEXTS: &[&str] = &[
    "anx_metrics_label",
    "anx_period_facts_title",
    "anx_trend_previous",
    "home_details",
    "home_mod_analytics_title",
    "home_mod_pulse_title",
    "home_no_data",
    "home_pulse_open",
    "home_setup_continue",
    "home_setup_title",
    "home_todo_all_clear",
    "home_todo_all_clear_sub",
    "home_todo_all_hidden",
    "home_todo_error",
    "home_todo_title",
    "nav_home",
];

/// Who took the picture of each day of the week, Sunday first, and where it is
/// from (`apps/dashboard/public/greeting`).
const PICTURES: [(&str, &str); 7] = [
    (
        "Yang Zhiyuan (Unsplash)",
        "https://unsplash.com/photos/misty-mountains-shrouded-in-blue-twilight-fog-1758637689971-fe6124e7cabd",
    ),
    (
        "Chensiyuan (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:1_pano_cuiping_yangshuo_2016.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2013_Rainbow_over_Washfold.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2015_Ribblehead_Viaduct_1.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2015_Swaledale_from_Kisdon_Hill.jpg",
    ),
    (
        "Kreuzschnabel (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2013_Cogden_Bridge.jpg",
    ),
    (
        "Moahim (Wikimedia Commons)",
        "https://commons.wikimedia.org/wiki/File:2018_-_Ch%C3%A2teau_fort_de_Lourdes.jpg",
    ),
];

/// What the activity card shows. A value it doesn't know counts as none.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    period: Period,
    metric: Measure,
}

/// What `pages/dashboard/general/home.html` shows. A block without its data says so.
#[derive(Serialize)]
struct HomePage {
    greeting: String,
    summary: String,
    picture: Picture,
    todo: Option<Todo>,
    figures: Vec<Figure>,
    health: Option<Health>,
    activity: Option<ActivityCard>,
    text: Texts,
}

#[derive(Serialize)]
struct Picture {
    src: String,
    credit: String,
    href: &'static str,
}

pub async fn home(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let activity = format!("/analytics/activity?period={}", asked.period.days());
    let (shell, tasks, analytics, widgets, activity, put_aside, timezone) = tokio::join!(
        page_frame::load(&engine, &visit.member, "/"),
        visit.ask_bot::<HomeTasks>("/home-tasks"),
        visit.ask_bot::<Analytics>("/analytics?period=7"),
        visit.ask_bot::<Widgets>("/home-widgets?sections=pulse"),
        visit.ask_bot::<Activity>(&activity),
        put_aside(&engine, &visit),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (put_aside, id) = (put_aside?, visit.guild_id());

    let todo = tasks.map(|tasks| Todo::of(tasks, &put_aside, id));
    let now = Utc::now().with_timezone(&timezone?);
    let page = HomePage {
        greeting: text_with(
            match now.hour() {
                18.. => "home_greeting_evening",
                12.. => "home_greeting_afternoon",
                _ => "home_greeting_morning",
            },
            &[("name", &visit.member.session.username)],
        ),
        summary: summary(todo.as_ref(), &state.guild_name),
        picture: Picture::of_day(now.weekday().num_days_from_sunday() as usize),
        todo,
        figures: analytics
            .map(|analytics| {
                let members_page = state.may_view("members").then(|| link_to(id, "/members"));
                figures(&analytics, members_page)
            })
            .unwrap_or_default(),
        health: widgets.and_then(|widgets| Health::of(widgets, id)),
        activity: activity.map(|activity| {
            let period = asked.period.allowed_by(&state.plan);
            ActivityCard::of(&activity, period, asked.metric, &state.plan, id)
        }),
        text: texts(TEXTS),
    };

    Ok(visit.show(TEMPLATE, &shell, "home", &page).await)
}

/// What the member put aside.
async fn put_aside(engine: &AEngine, visit: &Visit) -> Result<PutAside, DbErr> {
    let saved =
        preferences::home_todo(&engine.db, visit.guild_id(), &visit.member.session.user_id).await?;
    Ok(serde_json::from_value(saved).unwrap_or_default())
}

/// How the server is doing, in a sentence.
fn summary(todo: Option<&Todo>, guild: &str) -> String {
    match todo {
        None => text("home_todo_error"),
        Some(todo) if todo.count == 0 => text_with("home_all_good", &[("guild", guild)]),
        Some(todo) => {
            let count = i64::try_from(todo.count).unwrap_or(i64::MAX);
            let parts = counted(count, "home_tasks_one", "home_tasks_count");
            text_with(
                "home_subtitle_issues",
                &[("parts", &parts), ("guild", guild)],
            )
        }
    }
}

impl Picture {
    fn of_day(day: usize) -> Self {
        let (author, href) = PICTURES[day % PICTURES.len()];
        Self {
            src: format!("/greeting/day-{day}.jpg"),
            credit: text_with("home_photo_by", &[("author", author)]),
            href,
        }
    }
}
