//! The ranking of another bot, brought here. The bot matches the members, and
//! writes their XP.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::{PATH, Tab, read, texts::TEXTS};
use base::common::web::response::Failure;
use guild_leveling::formulaires::{Deed, RankingImport, read_captures};
use pages_core::dashboard::shared::{
    answers::refusal_texts,
    figures::measures::CountedTab,
    forms::htmx_forms::is_from_htmx,
    page::{
        member_visit::{Visit, render_page},
        page_links::link_to,
    },
    writing::translated_texts::{Texts, number, text, text_with, texts},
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
    /// The button to push again: the bot still reads the ranking of the other one.
    asks_again: Option<&'static str>,
    report: Option<Report>,
}

#[derive(Serialize)]
struct Report {
    is_dry: bool,
    title: String,
    imported_label: String,
    imported: String,
    failed: String,
    /// The members who left the server; `None` without any.
    left: Option<String>,
    created: String,
    level_changes: String,
    xp_lowered: String,
    refused_title: String,
    refused: Vec<Refused>,
}

/// `POST /leveling/import`, as the bot answers it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    pending: bool,
    fetched: i64,
    dry_run: bool,
    imported_count: i64,
    failed_count: i64,
    failed_members: Vec<Refused>,
    left_count: i64,
    created_count: i64,
    level_change_count: i64,
    xp_lowered_count: i64,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Refused {
    username: String,
    display_name: String,
    reason: String,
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
    text: Texts,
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

impl From<Answer> for Report {
    fn from(answer: Answer) -> Self {
        let is_dry = answer.dry_run;
        let failed = number(answer.failed_count);
        Self {
            is_dry,
            title: text(if is_dry {
                "lv_import_result_dry_run"
            } else {
                "lv_import_result"
            }),
            imported_label: text(if is_dry {
                "lv_import_matched"
            } else {
                "lv_success"
            }),
            imported: number(answer.imported_count),
            left: (answer.left_count > 0).then(|| number(answer.left_count)),
            created: number(answer.created_count),
            level_changes: number(answer.level_change_count),
            xp_lowered: number(answer.xp_lowered_count),
            refused_title: text_with("lv_import_failed_title", &[("count", &failed)]),
            failed,
            refused: answer.failed_members,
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
        (body, format!("&source={}", urlencoding::encode(source)))
    };
    let path = format!("/leveling/import?dry_run={}{from}", u8::from(is_dry));
    let answer = visit
        .send_to_bot(Method::POST, &path, &body)
        .await
        .map_err(refusal_texts::refusal_text)?;
    let answer: Answer =
        serde_json::from_value(answer).map_err(|_| text("lv_import_err_failed"))?;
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
        text: texts(TEXTS),
    };
    let mut answer = render_page(request, OUTCOME, None, "imported", &drawn);
    if is_form {
        let form = HeaderValue::from_static("#import");
        answer.headers_mut().insert("hx-retarget", form);
    }
    answer
}
