//! What the steps `levels`, `economy` and `economy-shop` write.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::told;
use crate::{
    level_choices::{Ladder, Rhythm, Tier},
    server_language::ServerLanguage,
};
use base_bot::relay::Refusal;
use base_discord::server_content::server::{Server, ask_server, server};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    economy::page_writes::{answer_of_write, sent_form_values},
    visit::{member_visit::Visit, server_choices::roles_to_give},
};
use forms_server_settings::FirstLevels;
use guild_core::access::Own;
use guild_economy::{
    formulaires::{GameSettings, Item},
    game_settings::settings_changes,
    objects::item_changes,
};
use guild_leveling::levels::role_rewards;
use tools::{
    answers::{refusal_texts, route_answers::read_answer_or_why},
    forms::htmx_forms::{accepted, with_failure_message},
    writing::translated_texts::{text, text_with},
};

/// What the bot answers for a role it made, or found there already.
#[derive(Deserialize)]
struct MadeRole {
    key: String,
    id: String,
    created: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MadeRoles {
    roles: Vec<MadeRole>,
    warnings: Vec<String>,
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

/// `POST …/levels`: the levels are turned on, then the roles they give are made and
/// attached. Answers `{ notes }`: what didn't go through as asked.
pub async fn set_up_levels(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<FirstLevels>(&request, FirstLevels::NAME).await?;
    let unknown = || refused("onb_levels_save_failed");
    let rhythm = Rhythm::named(form.rhythm()).ok_or_else(unknown)?;
    let ladder = match form.roles_to_make() {
        Some((names, count)) => {
            let language = ServerLanguage::of(&visit).await;
            let ladder = Ladder::named(names).and_then(|names| names.tiers(count, language));
            Some(ladder.ok_or_else(unknown)?)
        }
        None => None,
    };
    let picked = if ladder.is_some() {
        Vec::new()
    } else {
        form.picked_roles()
    };
    check_roles(&visit, &picked).await?;

    let settings = rhythm.settings();
    let saved = visit.send_to_bot(Method::PATCH, "/leveling", &settings);
    saved.await.map_err(told)?;

    let mut notes = Vec::new();
    let mut count_made = 0;
    if let Some(ladder) = ladder {
        let made = make_roles(&visit, &ladder).await?;
        notes = made.warnings;
        count_made = made.roles.iter().filter(|role| role.created).count();
        for role in &made.roles {
            if let Some(tier) = ladder.iter().find(|tier| tier.key() == role.key) {
                notes.extend(give(&visit, tier.level, &role.id).await);
            }
        }
    }
    for (level, role) in picked {
        notes.extend(give(&visit, level, role).await);
    }
    let answer = Json(json!({ "notes": notes })).into_response();
    Ok(match count_made {
        0 => answer,
        1 => with_failure_message(answer, &text("onb_levels_role_created")),
        count => {
            let said = text_with("onb_levels_roles_created", &[("count", &count.to_string())]);
            with_failure_message(answer, &said)
        }
    })
}

/// Refuses a role that isn't of the server, or that nobody can be given. One just made
/// is missing from what is kept of the server: Discord is then asked again.
async fn check_roles(visit: &Visit, picked: &[(i32, &str)]) -> Result<(), Failure> {
    if picked.is_empty() {
        return Ok(());
    }
    let id = visit.guild_id();
    let are_there = |server: Option<&Server>| {
        let roles = server.map(roles_to_give).unwrap_or_default();
        let is_there = |id: &str| roles.iter().any(|role| role.id == id);
        picked.iter().all(|(_, id)| is_there(id))
    };
    let kept = server(id).await?;
    if are_there((*kept).as_ref()) || are_there(ask_server(id).await?.as_ref()) {
        Ok(())
    } else {
        Err(refused("onb_levels_save_failed"))
    }
}

/// The highest first: Discord puts each new role under those already there.
async fn make_roles(visit: &Visit, ladder: &[Tier]) -> Result<MadeRoles, Failure> {
    let asked: Vec<Value> = ladder.iter().rev().map(Tier::asked).collect();
    let body = json!({ "roles": asked });
    let made = visit.send_to_bot(Method::POST, "/server-template/roles", &body);
    let made = made.await.map_err(told)?;
    Ok(serde_json::from_value(made)?)
}

/// Gives `role_id` at `level`. What to say when it couldn't be: the other levels don't
/// wait for this one.
async fn give(visit: &Visit, level: i32, role_id: &str) -> Option<String> {
    let reward = JsonBody(json!({ "level": level, "roleId": role_id }));
    let member = Own(visit.member.clone());
    let added = read_answer_or_why::<Value>(role_rewards::add(visit.engine(), member, reward));
    let refusal: Refusal = added.await.err()?;
    Some(if refusal.status == StatusCode::CONFLICT {
        text_with("onb_levels_tier_kept", &[("level", &level.to_string())])
    } else {
        refusal_texts::refusal_text(refusal)
    })
}

/// `POST …/economy`: the currency and what it pays. The shop opens with it: the next
/// step fills it.
pub async fn set_up_economy(visit: Visit, request: Page) -> Result<Response, Failure> {
    let mut sent = sent_form_values::<GameSettings>(&request).await?;
    if sent["currencyName"].as_str().is_none_or(str::is_empty) {
        return Err(refused("onb_economy_currency_name_required"));
    }
    for module in ["enabled", "shopEnabled"] {
        sent[module] = json!(true);
    }
    let body = JsonBody(sent);
    let saved = settings_changes::change(visit.engine(), visit.member.clone(), body);
    answer_of_write(saved).await?;
    let done = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(
        done,
        &text("api_ok_update_economy_config"),
    ))
}

/// `POST …/shop`: one of the objects offered, at the price the member gave it.
pub async fn sell_item(visit: Visit, request: Page) -> Result<Response, Failure> {
    let item = JsonBody(sent_form_values::<Item>(&request).await?);
    let saved = item_changes::save_item(visit.engine(), visit.member.clone(), item);
    answer_of_write(saved).await?;
    let done = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(done, &text("api_ok_save_rpg_item")))
}
