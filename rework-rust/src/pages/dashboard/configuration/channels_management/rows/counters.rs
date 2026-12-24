//! `/channels-management/stats/own/{row}`: the counters of the server's own.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};
use std::ops::ControlFlow;

use super::{
    super::{
        Asked, PATH, Tab, answer,
        writes::{ask, finish, in_path},
    },
    RowState, Which, alter, draw, keys, place_of_row, put_row, row_changed_meanwhile, rows_in,
    sent_row, settled, unread,
};
use crate::voice::counters;
use base::common::web::response::Failure;
use formulaires::channels_management::OwnCounter;
use guild_channels::threads::auto_threads::{Doing, enter};
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, refused, saved_form},
    page::member_visit::{OwnVisit, Visit},
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management/_own_counter.html";

/// `GET …/new`: one more.
pub async fn new_counter(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    show(&visit, request, Which::New).await
}

pub async fn save_counter(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let (key, row, sent) = sent_row(&request, OwnCounter::NAME, OwnCounter::body).await;
    let done = match sent {
        Ok(()) => store(&visit, &key, &row).await,
        Err(failure) => Err(failure),
    };
    let back = Asked::default().address(visit.guild_id(), Tab::Counters);
    let state = RowState::of(&counters::own_address(&visit), &key);
    let is_done = done.is_ok();
    match settled(&request, &back, state, row, done).await {
        ControlFlow::Break(response) => Ok(response),
        ControlFlow::Continue(which) => {
            let part = show(&visit, request, which).await?;
            Ok(if is_done { saved_form(part) } else { part })
        }
    }
}

/// `POST …/{row}/{change}`: `delete`.
pub async fn change_counter(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    check_action(&request).await?;
    let (key, change) = (in_path(&request, "row"), in_path(&request, "change"));
    let asked = Asked::default();
    let mut config = config(&visit).await?;
    let mut rows = own_in(&config);
    let done = match keys(&rows).iter().position(|each| *each == key) {
        Some(at) if alter(&mut rows, at, &change) => save_counters(&visit, &mut config, rows).await,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
        None => Err(row_changed_meanwhile()),
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::Counters);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::Counters, &asked, |part| part).await
}

async fn show(visit: &Visit, request: Page, which: Which) -> Result<Response, Failure> {
    let drawn = counters::own_counter(visit, which)
        .await
        .ok_or_else(unread)?;
    let form: OwnCounter = request.form(OwnCounter::NAME);
    Ok(draw(request, TEMPLATE, form, drawn))
}

/// What the bot is sent back with the list: whether the counters are on, and theirs.
struct Config {
    is_on: bool,
    settings: Map<String, Value>,
}

async fn config(visit: &Visit) -> Result<Config, Failure> {
    let saved = answer::ask(visit).await.ok_or_else(unread)?;
    let mut settings = saved.stats_config.unwrap_or_default();
    counters::leave_empty_channels(&mut settings);
    Ok(Config {
        is_on: saved.stats_enabled,
        settings,
    })
}

fn own_in(config: &Config) -> Vec<Value> {
    rows_in(config.settings.get(counters::OWN).unwrap_or(&Value::Null))
}

/// Tells where the counter is once saved.
async fn store(visit: &Visit, key: &str, row: &Value) -> Result<usize, Failure> {
    let mut config = config(visit).await?;
    let mut rows = own_in(&config);
    let at = place_of_row(&keys(&rows), key)?;
    let at = put_row(&mut rows, at, row);
    save_counters(visit, &mut config, rows).await?;
    Ok(at)
}

async fn save_counters(
    visit: &Visit,
    config: &mut Config,
    rows: Vec<Value>,
) -> Result<(), Failure> {
    config
        .settings
        .insert(counters::OWN.to_string(), rows.into());
    let body = json!({ "statsEnabled": config.is_on, "statsConfig": config.settings });
    ask(visit, Method::PATCH, PATH, body).await.map(|_| ())
}
