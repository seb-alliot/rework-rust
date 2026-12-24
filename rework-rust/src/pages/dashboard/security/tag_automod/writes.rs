//! What the page writes: its settings, each part as it changes, and its rules.
use runique::{http::request::Request as Page, prelude::*, success};

use super::{
    Asked, TAB,
    settings::{Known, template_settings, wave_preset_settings},
    show,
};
use base::common::web::response::Failure;
use guild_automod::{
    formulaires::{
        TagAutomodSettings, TagRule,
        tag_sanctions::{LONGEST_TAG, tags_in},
    },
    tag_automod::{check_removal, check_write, rules, settings},
};
use pages_core::dashboard::{
    security::{answers::show_page_again, filter_tabs::filter_page},
    shared::{
        forms::htmx_forms::{
            check_action, is_from_htmx, moved_to, refused, saying_failed, with_failure_message,
        },
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::{text, text_with},
    },
};

pub use pages_core::dashboard::shared::forms::htmx_forms::sent_field;

/// The tags written at once, at most.
const MOST_AT_ONCE: usize = 20;

/// `POST /security/filters/tags/settings/{part}`: a part, as it changes.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_write(&engine.db, &visit.member).await?;
    let part = request.get_path("part").unwrap_or_default();
    let mut form = request.form::<TagAutomodSettings>(TagAutomodSettings::NAME);
    if !form.keep_part(part, !sent_field(&request, "presetOn").is_empty()) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let written = settings::save_sent(&engine, &visit.member, form, &request).await;
    answer(&engine, &visit, request, written.map(|()| None)).await
}

/// `POST /security/filters/tags/templates/{template}`: one that saves at once.
pub async fn apply_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = request.get_path("template").and_then(template_settings);
    let said = Some(text("tam_tpl_applied"));
    write_known(&engine, &visit, request, asked, said).await
}

/// `POST /security/filters/tags/wave-presets/{preset}`
pub async fn pick_wave_preset(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = request.get_path("preset").and_then(wave_preset_settings);
    write_known(&engine, &visit, request, asked, None).await
}

async fn write_known(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Option<Known>,
    said: Option<String>,
) -> Result<Response, Failure> {
    check_write(&engine.db, &visit.member).await?;
    let Some((row, names)) = asked else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = match check_action(&request).await {
        Ok(()) => settings::change(engine, &visit.member, row, names).await,
        Err(why) => Err(why),
    };
    answer(engine, visit, request, written.map(|()| said)).await
}

/// `POST /security/filters/tags/rules`: the rule of the assistant, or one for each
/// of the tags written there.
pub async fn add_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_write(&engine.db, &visit.member).await?;
    let sent_rules = match rules_in(&request) {
        Ok(sent_rules) => sent_rules,
        Err(why) => return answer(&engine, &visit, request, Err(why)).await,
    };
    let total = sent_rules.len();
    for (added, rule) in sent_rules.into_iter().enumerate() {
        let Err(why) = rules::add(&engine, &visit.member, rule, &request).await else {
            continue;
        };
        if added == 0 {
            return answer(&engine, &visit, request, Err(why)).await;
        }
        let said = text_with(
            "tam_wiz_bulk_partial",
            &[("count", &added.to_string()), ("total", &total.to_string())],
        );
        let page = filter_page(visit.guild_id(), TAB);
        if !is_from_htmx(&request.headers) {
            let why = Failure::refused(StatusCode::BAD_REQUEST, &said);
            return Ok(refused(&request, why, &page).await);
        }
        let parts = show(&engine, &visit, request, Asked::default()).await?;
        return Ok(moved_to(saying_failed(parts, &said), &page));
    }
    let said = if is_bulk(&request) {
        text_with("tam_wiz_bulk_created", &[("count", &total.to_string())])
    } else {
        text("tam_wiz_created")
    };
    answer(&engine, &visit, request, Ok(Some(said))).await
}

/// `POST /security/filters/tags/rules/{rule_id}/{change}`: `write` it from the
/// assistant, `switch` it, `keep` the block of a wave, or `remove` it.
pub async fn change_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let change = request.get_path("change").unwrap_or_default().to_string();
    if change == "remove" {
        check_removal(&engine.db, &visit.member).await?;
    } else {
        check_write(&engine.db, &visit.member).await?;
    }
    let id = request.get_path("rule_id").unwrap_or_default().to_string();
    let member = &visit.member;
    // The form of the assistant is checked with what it holds.
    let checked = match change.as_str() {
        "write" => Ok(()),
        _ => check_action(&request).await,
    };
    let (written, said) = match (checked, change.as_str()) {
        (Err(why), _) => (Err(why), None),
        (Ok(()), "write") => {
            let rule = rule_in(&request);
            let written = rules::save_sent(&engine, member, &id, rule, &request).await;
            (written, Some("tam_wiz_updated"))
        }
        (Ok(()), "switch") => {
            let is_on = sent_field(&request, "enabled") == "on";
            (rules::switch(&engine, member, &id, is_on).await, None)
        }
        (Ok(()), "keep") => {
            let written = rules::keep_block(&engine, member, &id).await;
            (written, Some("tam_block_permanent_done"))
        }
        (Ok(()), "remove") => (rules::remove(&engine, member, &id).await, None),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written.map(|()| said.map(text))).await
}

/// The page once it is written, saying what there is to say, or why it is refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Option<String>, Failure>,
) -> Result<Response, Failure> {
    let page = filter_page(visit.guild_id(), TAB);
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(show_page_again(&request, None, &page).await);
    }
    let target = request.headers.get("hx-target");
    let is_whole = target.is_some_and(|target| target == "tag-automod");
    let mut parts = show(engine, visit, request, Asked::default()).await?;
    if is_whole {
        // Neither the assistant nor the templates are open any more.
        parts = moved_to(parts, &page);
    }
    Ok(match said {
        Some(said) => with_failure_message(parts, &said),
        None => parts,
    })
}

fn is_bulk(request: &Page) -> bool {
    sent_field(request, "targetType") == "TEXT" && sent_field(request, "bulk") == "many"
}

/// The rule the assistant holds.
fn rule_in(request: &Page) -> TagRule {
    let mut rule = request.form::<TagRule>(TagRule::NAME);
    rule.settle(!sent_field(request, "escalate").is_empty());
    rule
}

/// The rules the assistant holds, not checked yet: one, or one by tag written at once.
pub fn rules_in(request: &Page) -> Result<Vec<TagRule>, Failure> {
    if !is_bulk(request) {
        return Ok(vec![rule_in(request)]);
    }
    let refusal = |why: String| Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    let tags = tags_in(sent_field(request, "patterns"));
    let is_long = |tag: &&String| tag.chars().count() > LONGEST_TAG;
    let long: Vec<&str> = tags.iter().filter(is_long).map(String::as_str).collect();
    if !long.is_empty() {
        let long = long.join(", ");
        return refusal(text_with("tam_wiz_bulk_too_long", &[("tags", &long)]));
    }
    if tags.is_empty() {
        return refusal(text("tam_wiz_need_target"));
    }
    if tags.len() > MOST_AT_ONCE {
        let most = MOST_AT_ONCE.to_string();
        return refusal(text_with("tam_wiz_bulk_too_many", &[("max", &most)]));
    }
    // Named after its tag, or after the name written followed by it.
    let named = sent_field(request, "name").trim();
    let is_named = sent_field(request, "isNamed") == "1" && !named.is_empty();
    let usual = if sent_field(request, "effect") == "ALLOW" {
        "tam_wiz_name_allow"
    } else {
        "tam_wiz_name_block"
    };
    let one = |tag: String| {
        let name = if is_named {
            let name = format!("{named} · {tag}");
            name.chars().take(TagRule::LONGEST_NAME).collect()
        } else {
            text_with(usual, &[("target", &tag)])
        };
        let mut rule = rule_in(request);
        rule.aim_at(&tag, &name);
        rule
    };
    Ok(tags.into_iter().map(one).collect())
}
