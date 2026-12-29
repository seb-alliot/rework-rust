//! The ranking of another bot, brought here. Ours only reads the captures.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::import_report::{Answer, Report};
use crate::{PATH, Tab, read, texts::TEXTS};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_core::access::Own;
use guild_leveling::{
    formulaires::{Deed, RankingImport, read_captures},
    ranking_import,
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{query_in, read_long_answer_or_why},
    },
    figures::measures::CountedTab,
    forms::{htmx_forms::is_from_htmx, htmx_places::placed_in},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

/// What it says, next to what it counted.
const OUTCOME: &str = "pages/dashboard/leveling/_level_import_outcome.html";

#[derive(Serialize)]
pub struct ImportTab {
    form: RankingImport,
    /// What the list of the ranking holds.
    json: String,
    outcome: Outcome,
}

/// What the import says and counted.
#[derive(Default, Serialize)]
struct Outcome {
    said: String,
    is_error: bool,
    /// The button to push again: the ranking of the other bot is still being read.
    asks_again: Option<&'static str>,
    report: Option<Report>,
}

/// What the answer draws, all of it in the page already.
#[derive(Serialize)]
struct Drawn {
    address: String,
    /// The form with what was read, to be checked before it is imported.
    read: Option<ImportTab>,
    outcome: Outcome,
    /// With the new count of the ranking.
    tabs: Vec<CountedTab>,
    text: &'static Texts,
}

impl ImportTab {
    pub fn empty(request: &Page) -> Self {
        Self {
            form: request.form(RankingImport::NAME),
            json: String::new(),
            outcome: Outcome::default(),
        }
    }
}

impl Outcome {
    fn told(said: String) -> Self {
        Self {
            said,
            ..Default::default()
        }
    }

    fn refused(why: String) -> Self {
        Self {
            is_error: true,
            ..Self::told(why)
        }
    }
}

/// `POST /leveling/import`: reads captures, tries the import or runs it.
pub async fn run(visit: &Visit, request: Page, here: &str) -> Result<Response, Failure> {
    let form = request.form::<RankingImport>(RankingImport::NAME);
    let captures = form.captures();
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let why = form.forms().errors().into_values().next();
            let why = why.unwrap_or_else(|| text("lv_import_err_failed"));
            return Ok(show(visit, request, here, Outcome::refused(why), None, false).await);
        }
    };
    if form.deed() == Deed::Read {
        return Ok(match extract(visit, &form, &captures).await {
            Ok(rows) => {
                let read = ImportTab {
                    json: rows,
                    outcome: Outcome::told(text("lv_import_ai_done")),
                    ..ImportTab::empty(&request)
                };
                show(visit, request, here, Outcome::default(), Some(read), false).await
            }
            Err(why) => show(visit, request, here, Outcome::refused(why), None, false).await,
        });
    }
    let outcome = import(visit, &form).await.unwrap_or_else(Outcome::refused);
    let is_done = form.deed() == Deed::Import && outcome.report.is_some();
    Ok(show(visit, request, here, outcome, None, is_done).await)
}

/// What the captures and the text hold, as JSON; else why there is none.
async fn extract(
    visit: &Visit,
    form: &RankingImport,
    captures: &[String],
) -> Result<String, String> {
    let captures = read_captures(captures).await.map_err(|error| {
        tracing::warn!(%error, "capture d'un classement illisible");
        text("lv_import_err_read")
    })?;
    let mut body = json!({ "images": captures });
    if !form.text().is_empty() {
        body["text"] = json!(form.text());
    }
    let answer = visit
        .send_to_bot(Method::POST, "/leveling/import/extract", &body)
        .await
        .map_err(refusal_texts::refusal_text)?;
    match answer.get("rows").filter(|rows| has_items(rows)) {
        Some(rows) => serde_json::to_string_pretty(rows).map_err(|_| text("lv_import_err_failed")),
        None => Err(text("lv_import_ai_empty")),
    }
}

fn has_items(list: &Value) -> bool {
    list.as_array().is_some_and(|items| !items.is_empty())
}

async fn import(visit: &Visit, form: &RankingImport) -> Result<Outcome, String> {
    let is_dry = form.deed() != Deed::Import;
    let source = form.source();
    let (body, from) = if source == RankingImport::FROM_FILE {
        (rows_of(&form.json())?, String::new())
    } else {
        let body = match form.api_key() {
            "" => json!({}),
            key => json!({ "apiKey": key }),
        };
        (
            body,
            format!("&source={}", runique::urlencoding::encode(source)),
        )
    };
    let asked = format!("/leveling/import?dry_run={}{from}", u8::from(is_dry));
    // Every member of the server may be read, then written.
    let answer: Answer = read_long_answer_or_why(async {
        let member = Own(visit.member.clone());
        let asked = query_in(&asked)?;
        ranking_import::import(visit.engine(), member, asked, JsonBody(body)).await
    })
    .await
    .map_err(refusal_texts::refusal_text)?;
    if answer.pending {
        let count = number(answer.fetched);
        return Ok(Outcome {
            asks_again: Some(if is_dry { "dry" } else { "real" }),
            ..Outcome::told(text_with("lv_import_source_fetching", &[("count", &count)]))
        });
    }
    let said = text(if is_dry {
        "lv_import_toast_dry_run"
    } else {
        "lv_import_toast_ok"
    });
    Ok(Outcome {
        report: Some(answer.into()),
        ..Outcome::told(said)
    })
}

/// The list written, or why it isn't one.
fn rows_of(json: &str) -> Result<Value, String> {
    if json.trim().is_empty() {
        return Err(text("lv_import_err_empty"));
    }
    let rows: Value = serde_json::from_str(json).map_err(|error| {
        let message = error.to_string();
        text_with("lv_import_err_json", &[("message", &message)])
    })?;
    if rows.is_array() {
        Ok(rows)
    } else {
        Err(text("lv_import_err_not_array"))
    }
}

/// `is_done`: the ranking changed, and its count with it.
async fn show(
    visit: &Visit,
    request: Page,
    here: &str,
    outcome: Outcome,
    read_rows: Option<ImportTab>,
    is_done: bool,
) -> Response {
    if !is_from_htmx(&request.headers) {
        let said = read_rows.map_or(outcome.said, |read| read.outcome.said);
        if outcome.is_error {
            error!(request.notices => said);
        } else {
            success!(request.notices => said);
        }
        return Redirect::to(here).into_response();
    }
    let tabs = if is_done {
        let count = read(visit).await.map(|answer| answer.stats.member_count);
        Tab::all(Tab::Import, visit.guild_id(), true, count)
    } else {
        Vec::new()
    };
    let is_form = read_rows.is_some();
    let drawn = Drawn {
        address: link_to(visit.guild_id(), PATH),
        read: read_rows,
        outcome,
        tabs,
        text: kept_texts(TEXTS),
    };
    let answer = render_page(request, OUTCOME, None, "imported", &drawn);
    if is_form {
        placed_in("#import", answer)
    } else {
        answer
    }
}
