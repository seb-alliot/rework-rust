//! The channel, the multipliers, the rewards and the roles given again.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    tab::{loaded_with_answer, part_or_page},
    told,
};
use crate::{
    Tab,
    answer::{Clans, RoleResync},
    tab_pages::{
        announcements::{self, Announcements},
        gains::{self, Multipliers},
        presets::LevelUpChannel,
        progression::{self, Resync, Rewards},
    },
};
use base::{
    bot::relay::Refusal,
    common::web::{request::JsonBody, response::Failure},
};
use guild_core::access::Own;
use guild_leveling::{
    formulaires::{LevelUpMessage, RoleMultiplier, RoleReward, XpGains},
    levels::role_rewards,
};
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::{
        form_choices,
        htmx_forms::{check_action, refused, why_refused, with_failure_message},
    },
    page::member_visit::Visit,
    writing::translated_texts::text,
};

const CHANNEL_FIELDS: &str = "pages/dashboard/leveling/_level_up_fields.html";

const CHANNEL_CARD: &str = "pages/dashboard/leveling/_level_up_channel.html";

const MULTIPLIERS: &str = "pages/dashboard/leveling/_xp_multipliers.html";

const REWARDS: &str = "pages/dashboard/leveling/_level_rewards.html";

const RESYNC: &str = "pages/dashboard/leveling/_level_role_resync.html";

/// Has the bot make the channel of the announcements, and pick it.
async fn make_channel(visit: &Visit) -> Result<(), Refusal> {
    visit
        .send_to_bot(Method::POST, "/leveling/level-up-channel", &json!({}))
        .await
        .map(|_| ())
}

/// `POST /leveling/annonces/channel`, with the message as it is written: one that
/// isn't saved yet stays in its field.
pub async fn create_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = Tab::Announcements.address(visit.guild_id());
    let form = request.form::<LevelUpMessage>(LevelUpMessage::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    if let Err(refusal) = make_channel(&visit).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let answer = match loaded_with_answer(&engine, &visit, &request, &here).await? {
        Ok(answer) => answer,
        Err(response) => return Ok(response),
    };
    let mut fields: Announcements =
        announcements::load(&visit, &answer.config, &request, None).await;
    if !form.message().is_empty() {
        fields.message = form.message().to_string();
    }
    let part = part_or_page(&visit, request, CHANNEL_FIELDS, fields, &here);
    Ok(with_failure_message(part, &text("lv_channel_created")))
}

/// `POST /leveling/presets/channel`: the same from the presets.
pub async fn create_channel_at_start(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let here = Tab::Presets.address(visit.guild_id());
    if let Err(refusal) = make_channel(&visit).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let answer = match loaded_with_answer(&engine, &visit, &request, &here).await? {
        Ok(answer) => answer,
        Err(response) => return Ok(response),
    };
    let channel = LevelUpChannel::load(&visit, &answer.config).await;
    let part = part_or_page(&visit, request, CHANNEL_CARD, channel, &here);
    Ok(with_failure_message(part, &text("lv_channel_created")))
}

/// `GET /leveling/gains/multipliers`: those the form holds (`xpMultipliers`), with
/// that of one more role (`roleId`, `times`) or without one (`removed`). They are only
/// saved with the tab.
pub async fn draw_multipliers(
    Query(sent): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Response {
    let one = |name: &str| {
        let sent = sent.iter().find(|(each, _)| each == name);
        sent.map(|(_, value)| value.as_str()).unwrap_or_default()
    };
    let removed = one("removed");
    let mut given: Vec<RoleMultiplier> = sent
        .iter()
        .filter(|(name, _)| name == XpGains::MULTIPLIERS)
        .filter_map(|(_, written)| RoleMultiplier::read(written))
        .filter(|multiplier| multiplier.role_id != removed)
        .collect();
    if let Some(added) = RoleMultiplier::added(one("roleId"), one("times")) {
        match given.iter_mut().find(|each| each.role_id == added.role_id) {
            Some(same) => *same = added,
            None => given.push(added),
        }
    }
    let (clans, roles) = tokio::join!(
        visit.ask_bot::<Clans>("/clans"),
        form_choices::roles(&visit)
    );
    let part: Multipliers = gains::multipliers(&given, clans.as_ref(), roles.as_deref());
    let here = Tab::Gains.address(visit.guild_id());
    part_or_page(&visit, request, MULTIPLIERS, part, &here)
}

/// `POST /leveling/progression/rewards`: the role of one more level.
pub async fn add_reward(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<RoleReward>(RoleReward::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let here = Tab::Progression.address(visit.guild_id());
            return Ok(refused(&request, why_refused(form.forms()), &here).await);
        }
    };
    let reward = json!({
        "level": form.cleaned::<i32>("level"),
        "roleId": form.cleaned::<String>("role_id"),
    });
    let added = read_answer_or_why::<Value>(async {
        role_rewards::add(visit.engine(), Own(visit.member.clone()), JsonBody(reward)).await
    })
    .await;
    let is_added = added.is_ok();
    let part = show_rewards(&engine, &visit, request, added).await?;
    Ok(if is_added {
        with_failure_message(part, &text("lv_toast_reward_added"))
    } else {
        part
    })
}

/// `POST /leveling/progression/rewards/{reward_id}/delete`.
pub async fn remove_reward(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let reward = request.get_path("reward_id").unwrap_or_default();
    let removed = read_answer_or_why::<Value>(async {
        role_rewards::remove(
            visit.engine(),
            Own(visit.member.clone()),
            path_with("reward_id", reward)?,
        )
        .await
    })
    .await;
    show_rewards(&engine, &visit, request, removed).await
}

async fn show_rewards(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    changed: Result<Value, Refusal>,
) -> Result<Response, Failure> {
    let here = Tab::Progression.address(visit.guild_id());
    if let Err(refusal) = changed {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let answer = match loaded_with_answer(engine, visit, &request, &here).await? {
        Ok(answer) => answer,
        Err(response) => return Ok(response),
    };
    let roles = form_choices::roles(visit).await;
    let part: Rewards = progression::rewards(&answer, roles.as_deref(), &request);
    Ok(part_or_page(visit, request, REWARDS, part, &here))
}

/// `POST /leveling/progression/resync/{deed}`: `start` has the bot give each member
/// the roles of their level, `stop` stops it.
pub async fn change_resync(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = match request.get_path("deed") {
        Some("start") => json!({}),
        Some("stop") => json!({ "stop": true }),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let here = Tab::Progression.address(visit.guild_id());
    let path = "/leveling/role-resync";
    let answer = match visit.send_to_bot(Method::POST, path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => return Ok(refused(&request, told(refusal), &here).await),
    };
    let resync = serde_json::from_value::<RoleResync>(answer).unwrap_or_default();
    let part = Resync::of(&resync);
    Ok(part_or_page(&visit, request, RESYNC, part, &here))
}

/// `GET /leveling/progression/resync-progress`, asked again while it runs.
pub async fn read_resync(visit: Visit, request: Page) -> Result<Response, Failure> {
    let Some(resync) = visit.ask_bot::<RoleResync>("/leveling/role-resync").await else {
        // Asked again later.
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let here = Tab::Progression.address(visit.guild_id());
    Ok(part_or_page(
        &visit,
        request,
        RESYNC,
        Resync::of(&resync),
        &here,
    ))
}
