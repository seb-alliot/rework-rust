//! What the page writes: its settings, each part as it changes, and its rules.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    success,
};

use super::{
    Asked, TAB,
    labels::{actions, lasts},
    settings::{
        completed, minutes, one_of, setting, settings_of, tags_in, template_settings,
        wave_preset_settings,
    },
    show,
};
use crate::{
    common::response::Failure,
    formulaires::security::{Kind, Written},
    guild::automod::tag_automod::{check_removal, check_write, rules, settings},
    pages::dashboard::{
        security::{answers::done, filter_tabs::filter_page, settings_cards::read_sent},
        shared::{
            htmx_forms::{check_action, is_from_htmx, moved_to, refused, saying, saying_failed},
            member_visit::{OwnVisit, Visit},
            translated_texts::{text, text_with},
        },
    },
};

/// The tags written at once, at most.
const MOST_AT_ONCE: usize = 20;
/// The letters of a tag, at most.
const LONGEST_TAG: usize = 4;
const LONGEST_NAME: usize = 80;
const USUAL_MINUTES_BEFORE_ESCALATION: i64 = 1440;

/// `POST /security/filters/tags/settings/{part}`: a part, as it changes.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_write(&engine.db, &visit.member).await?;
    let nothing = StrMap::new();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let part = request.get_path("part").unwrap_or_default();
    let Some(asked) = settings_of(part, sent) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = match read_sent(&request, [], asked).await {
        Ok(written) => settings::change(&engine, &visit.member, &completed(written, sent)).await,
        Err(why) => Err(why),
    };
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
    asked: Option<Value>,
    said: Option<String>,
) -> Result<Response, Failure> {
    check_write(&engine.db, &visit.member).await?;
    let Some(Value::Object(asked)) = asked else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let written = match check_action(&request).await {
        Ok(()) => settings::change(engine, &visit.member, &asked).await,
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
    let drafts = match drafts_in(&request).await {
        Ok(drafts) => drafts,
        Err(why) => return answer(&engine, &visit, request, Err(why)).await,
    };
    let total = drafts.len();
    for (added, draft) in drafts.iter().enumerate() {
        let Err(why) = rules::add(&engine, &visit.member, draft).await else {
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
    let (asked, said) = match change.as_str() {
        "write" => match drafts_in(&request).await {
            Ok(mut drafts) => (drafts.pop(), Some("tam_wiz_updated")),
            Err(why) => return answer(&engine, &visit, request, Err(why)).await,
        },
        "switch" => {
            let is_on = sent(&request, "enabled") == "on";
            (json!({ "enabled": is_on }).as_object().cloned(), None)
        }
        "keep" => (
            json!({ "permanent": true }).as_object().cloned(),
            Some("tam_block_permanent_done"),
        ),
        "remove" => (None, None),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    // The form of the assistant is checked with what it holds.
    let checked = match change.as_str() {
        "write" => Ok(()),
        _ => check_action(&request).await,
    };
    let written = match (checked, asked) {
        (Err(why), _) => Err(why),
        (Ok(()), Some(asked)) => rules::change(&engine, &visit.member, &id, &asked).await,
        (Ok(()), None) => rules::remove(&engine, &visit.member, &id).await,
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
        return Ok(done(&request, None, &page).await);
    }
    let target = request.headers.get("hx-target");
    let is_whole = target.is_some_and(|target| target == "tag-automod");
    let mut parts = show(engine, visit, request, Asked::default()).await?;
    if is_whole {
        // Neither the assistant nor the templates are open any more.
        parts = moved_to(parts, &page);
    }
    Ok(match said {
        Some(said) => saying(parts, &said),
        None => parts,
    })
}

pub fn sent<'a>(request: &'a Page, name: &str) -> &'a str {
    request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get(name))
        .map_or("", String::as_str)
}

fn is_bulk(request: &Page) -> bool {
    sent(request, "targetType") == "TEXT" && sent(request, "bulk") == "many"
}

/// The rules the assistant holds, as the bot names their fields: one, or one by tag
/// written at once.
pub async fn drafts_in(request: &Page) -> Result<Vec<Map<String, Value>>, Failure> {
    let draft = draft_in(request).await?;
    if !is_bulk(request) {
        return Ok(vec![draft]);
    }
    let refusal = |why: String| Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    let tags = tags_in(sent(request, "patterns"));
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
    let named = draft["name"].as_str().unwrap_or_default().to_string();
    let is_named = sent(request, "isNamed") == "1" && !named.is_empty();
    let usual = if draft["effect"] == "ALLOW" {
        "tam_wiz_name_allow"
    } else {
        "tam_wiz_name_block"
    };
    let one = |tag: String| {
        let name = if is_named {
            let name = format!("{named} · {tag}");
            name.chars().take(LONGEST_NAME).collect()
        } else {
            text_with(usual, &[("target", &tag)])
        };
        let mut rule = draft.clone();
        rule.insert("name".to_string(), json!(name));
        rule.insert("pattern".to_string(), json!(tag));
        if rule["matchMode"] == "REGEX" {
            rule.insert("matchMode".to_string(), json!("EXACT"));
        }
        rule
    };
    Ok(tags.into_iter().map(one).collect())
}

async fn draft_in(request: &Page) -> Result<Map<String, Value>, Failure> {
    let action = sent(request, "action");
    let escalates =
        !["KICK", "SOFTBAN", "BAN"].contains(&action) && !sent(request, "escalate").is_empty();
    let action_among = |name: &str| {
        let offered = actions(|_| true);
        let offered = offered.iter().map(|action| action.value.to_string());
        setting(name, Kind::Choice(offered.collect(), Written::Text))
    };
    let mut asked = vec![
        setting("name", Kind::Text),
        one_of("effect", ["BLOCK", "ALLOW"]),
        one_of("targetType", ["SERVER", "TEXT"]),
        action_among("action"),
        setting("roleId", Kind::Text),
        setting("message", Kind::Text),
        setting("source", Kind::Text),
    ];
    if sent(request, "targetType") == "TEXT" {
        asked.push(setting("pattern", Kind::Text));
        asked.push(one_of("matchMode", ["EXACT", "CONTAINS", "REGEX"]));
    } else {
        for name in ["targetGuildId", "targetName", "targetIcon"] {
            asked.push(setting(name, Kind::Text));
        }
    }
    if lasts(action) {
        asked.push(minutes("durationMin"));
    }
    if escalates {
        asked.push(minutes("escalateAfterMin"));
        asked.push(action_among("escalateAction"));
        asked.push(minutes("escalateDurationMin"));
    }
    let mut draft = read_sent(request, [], asked).await?;

    // What isn't asked is emptied: the rule may have held it before.
    for name in [
        "durationMin",
        "escalateAfterMin",
        "escalateAction",
        "escalateDurationMin",
    ] {
        draft.entry(name).or_insert(Value::Null);
    }
    for name in ["targetName", "targetIcon", "roleId", "escalateAction"] {
        if let Some(value) = draft.get_mut(name)
            && value.as_str().is_some_and(str::is_empty)
        {
            *value = Value::Null;
        }
    }
    if escalates {
        for (name, usual) in [
            ("escalateAfterMin", json!(USUAL_MINUTES_BEFORE_ESCALATION)),
            ("escalateAction", json!("KICK")),
        ] {
            if draft[name].is_null() {
                draft.insert(name.to_string(), usual);
            }
        }
    }
    Ok(draft)
}
