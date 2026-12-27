//! `/channels-management/auto-thread/rules/{config_id}/naming/{row}`: how the threads
//! opened by themselves are named, tried in their order. One more is there at once, as
//! in the old dashboard. The bot checks a rule that reads a pattern: its engine alone
//! tells whether it can. Those of a draft are checked once all of it is saved.
//!
//! Those that are saved have no id: their key is a print of what they hold with their
//! place, so that it changes with nothing but the rule itself.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
use std::ops::ControlFlow;

use super::{
    super::{
        Asked, Tab, said_by_the_bot,
        writes::{finish, in_path},
    },
    Asker, RowState, Which, alter_at, draw, ids, kept_as_it_is, prints, row_changed_meanwhile,
    rows_in, sent_row, settled, unread,
};
use crate::threads::auto_threads as rules_page;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use forms_channels_management::NamingRule;
use guild_channels::threads::{
    auto_threads::{self, Doing, enter, naming_rules},
    thread_drafts::is_draft,
};
use guild_core::access::Own;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    forms::htmx_forms::{check_action, refused, saved_form},
};

const TEMPLATE: &str = "pages/dashboard/configuration/channels_management/_naming_rule.html";
/// What the bot says of a rule without its text (`AutoThreadConfigError`).
const VALUE_MISSING: &str = "naming_rule_value_required";

pub async fn save_naming_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    Box::pin(save(&engine, &visit, request, Asker::Button)).await
}

async fn save(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asker: Asker,
) -> Result<Response, Failure> {
    let config_id = in_path(&request, "config_id");
    let (key, row, sent) = sent_row(&request, NamingRule::NAME, NamingRule::body).await;
    let done = match sent {
        Ok(()) => store(engine, visit, &config_id, &key, &row).await,
        Err(failure) => Err(failure),
    };
    let (done, rows) = match done {
        Ok((at, rows)) => (Ok(at), rows),
        Err(failure) => (Err(failure), Vec::new()),
    };
    let has_same_key = is_draft(&config_id);
    let asked = Asked {
        config: Some(config_id),
        ..Asked::default()
    };
    let back = asked.address(visit.guild_id(), Tab::AutoThread);
    let list = list_of(visit, &request);
    let state = RowState::of(&list, &key);
    let is_done = done.is_ok();
    match settled(&request, &back, state, row, done).await {
        ControlFlow::Break(response) => Ok(response),
        ControlFlow::Continue(which) => {
            if let Some(kept) = kept_as_it_is(asker, is_done, has_same_key) {
                return Ok(kept);
            }
            let part = show(request, &list, which, &rows);
            let says_so = is_done && asker == Asker::Button;
            Ok(if says_so { saved_form(part) } else { part })
        }
    }
}

/// `POST …/{row}/{change}`: `up`, `down` or `delete`; `add` for one more, and `keep`
/// for the fields of one, once they are changed.
pub async fn change_naming_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    let (key, change) = (in_path(&request, "row"), in_path(&request, "change"));
    if change == "keep" {
        // Its own form checks the token.
        return Box::pin(save(&engine, &visit, request, Asker::Change)).await;
    }
    check_action(&request).await?;
    let config_id = in_path(&request, "config_id");
    if change == "add" {
        return Box::pin(add(&engine, &visit, request, &config_id)).await;
    }
    let done = alter_saved(&engine, &visit, &config_id, (&key, &change)).await;
    let asked = Asked {
        config: Some(config_id),
        ..Asked::default()
    };
    if let Err(failure) = done {
        let back = asked.address(visit.guild_id(), Tab::AutoThread);
        return Ok(refused(&request, failure, &back).await);
    }
    finish(&engine, &visit, request, Tab::AutoThread, &asked, |part| {
        part
    })
    .await
}

async fn add(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    config_id: &str,
) -> Result<Response, Failure> {
    let held = naming_rules::hold_configuration(engine, &visit.member, config_id).await?;
    let mut rows = held.rules();
    let at = rows.len();
    rows.push(rules_page::usual_rule());
    let rows = held.save(engine, &visit.member, rows).await?;
    let list = list_of(visit, &request);
    Ok(show(request, &list, Which::At(at), &rows))
}

fn list_of(visit: &Visit, request: &Page) -> String {
    rules_page::naming_address(visit, &in_path(request, "config_id"))
}

/// `rows`: those saved, for the one `which` is among them.
fn show(request: Page, list: &str, which: Which, rows: &[Value]) -> Response {
    let drawn = rules_page::one_rule(list, which, rows);
    let form: NamingRule = request.form(NamingRule::NAME);
    draw(request, TEMPLATE, form, drawn)
}

/// Puts `rules` in the place of those of the saved configuration `id`.
pub async fn put_all_rules(
    engine: &AEngine,
    visit: &Visit,
    id: &str,
    rules: Vec<Value>,
) -> Result<(), Failure> {
    check_patterns(visit, id, &rules).await?;
    let held = naming_rules::hold_configuration(engine, &visit.member, id).await?;
    held.save(engine, &visit.member, rules).await.map(|_| ())
}

/// The configuration `id`, as the bot takes it back.
pub async fn config(visit: &Visit, id: &str) -> Result<Value, Failure> {
    let read = auto_threads::read_configs(visit.engine(), Own(visit.member.clone()));
    let answer = read_long_answer_or_say::<Value>(read).await;
    let answer = answer.map_err(|why| Failure::refused(StatusCode::BAD_GATEWAY, &why))?;
    let mut configs = rows_in(&answer["configs"]).into_iter();
    let found = configs.find(|config| config["id"].as_str() == Some(id));
    found.ok_or_else(row_changed_meanwhile)
}

/// The keys of `rules`: only those of a draft have an id.
pub fn rule_keys(rules: &[Value]) -> Vec<String> {
    if rules.iter().all(|rule| rule["id"].is_string()) {
        ids(rules)
    } else {
        let prints = prints(rules).into_iter().enumerate();
        prints.map(|(at, print)| format!("{print}-{at}")).collect()
    }
}

/// Where the rule `key` is among `rules`.
fn rule_at(rules: &[Value], key: &str) -> Result<usize, Failure> {
    let keys = rule_keys(rules);
    let print_of = |key: &str| key.split('-').next().map(str::to_string);
    let same = keys.iter().position(|each| each == key);
    // Someone moved it meanwhile.
    let moved = || keys.iter().position(|each| print_of(each) == print_of(key));
    same.or_else(moved).ok_or_else(row_changed_meanwhile)
}

/// Puts `row` in `rows`, at the place of the one whose key is `key`.
fn put_rule(rows: &mut [Value], key: &str, row: &Value) -> Result<usize, Failure> {
    let at = rule_at(rows, key)?;
    // A rule that no longer asks for a text leaves the one it had.
    rows[at] = row.clone();
    Ok(at)
}

/// Tells where the rule is once saved, among those that are.
async fn store(
    engine: &AEngine,
    visit: &Visit,
    config_id: &str,
    key: &str,
    row: &Value,
) -> Result<(usize, Vec<Value>), Failure> {
    if !is_draft(config_id) {
        check_patterns(visit, config_id, std::slice::from_ref(row)).await?;
    }
    let held = naming_rules::hold_configuration(engine, &visit.member, config_id).await?;
    let mut rows = held.rules();
    let at = put_rule(&mut rows, key, row)?;
    let rows = held.save(engine, &visit.member, rows).await?;
    Ok((at, rows))
}

async fn alter_saved(
    engine: &AEngine,
    visit: &Visit,
    config_id: &str,
    (key, change): (&str, &str),
) -> Result<(), Failure> {
    let held = naming_rules::hold_configuration(engine, &visit.member, config_id).await?;
    let mut rows = held.rules();
    let at = rule_at(&rows, key)?;
    let row_keys = rule_keys(&rows);
    alter_at(&mut rows, &row_keys, &row_keys[at], change)?;
    held.save(engine, &visit.member, rows).await.map(|_| ())
}

/// Refuses the pattern the bot would refuse in `rules`. No route of it only checks one:
/// it is asked to save the pattern before a rule without its text, which it always
/// refuses. It checks them in their order and writes nothing when one is refused
/// (`normalizeAutoThreadConfig`): once it gets to the second, the pattern is right.
async fn check_patterns(visit: &Visit, config_id: &str, rules: &[Value]) -> Result<(), Failure> {
    let path = format!("/auto-thread/configs/{}", urlencoding::encode(config_id));
    let is_pattern = |rule: &&Value| rule["type"].as_str() == Some(naming_rules::PATTERN);
    for pattern in rules.iter().filter(is_pattern) {
        let without_text = json!({ "type": "template", "value": "" });
        let sent = json!({
            "name": "-",
            "namingMode": "custom",
            "namingRules": [pattern, without_text],
        });
        match visit.send_to_bot(Method::PUT, &path, &sent).await {
            Err(refusal) if refusal.code.as_deref() == Some(VALUE_MISSING) => {}
            Err(refusal) => {
                let status = refusal.status;
                return Err(Failure::refused(
                    status,
                    &said_by_the_bot::refusal_text(refusal),
                ));
            }
            Ok(_) => return Err(unread()),
        }
    }
    Ok(())
}
