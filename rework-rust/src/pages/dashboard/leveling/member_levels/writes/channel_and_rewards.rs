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
        progression::{self, Resync, Rewards, read_resync_now},
    },
};
use base_bot::relay::Refusal;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_core::access::Own;
use guild_leveling::{
    announcement_channel,
    formulaires::{LevelUpMessage, RoleMultiplier, RoleReward, XpGains},
    levels::{role_catch_up, role_rewards},
};
use page_clans::read_overview;
use tools::{
    answers::route_answers::{path_with, read_answer_or_why, read_long_answer_or_why},
    forms::htmx_forms::{check_action, refused, why_refused, with_failure_message},
    writing::translated_texts::text,
};

const CHANNEL_FIELDS: &str = "pages/dashboard/leveling/_level_up_fields.html";

const CHANNEL_CARD: &str = "pages/dashboard/leveling/_level_up_channel.html";

const MULTIPLIERS: &str = "pages/dashboard/leveling/_xp_multipliers.html";

const REWARDS: &str = "pages/dashboard/leveling/_level_rewards.html";

const RESYNC: &str = "pages/dashboard/leveling/_level_role_resync.html";

/// Makes the channel of the announcements, and picks it.
async fn make_channel(visit: &Visit) -> Result<Value, Refusal> {
    let member = Own(visit.member.clone());
    // Several questions to Discord: longer than the other writes.
    read_long_answer_or_why(announcement_channel::make(visit.engine(), member)).await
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
        read_overview::<Clans>(&visit),
        server_choices::roles(&visit)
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
    let roles = server_choices::roles(visit).await;
    let part: Rewards = progression::rewards(&answer, roles.as_deref(), &request);
    Ok(part_or_page(visit, request, REWARDS, part, &here))
}

/// `POST /leveling/progression/resync/{deed}`: `start` gives each member the roles
/// of their level, `stop` stops it.
pub async fn change_resync(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = match request.get_path("deed") {
        Some("start") => json!({}),
        Some("stop") => json!({ "stop": true }),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let here = Tab::Progression.address(visit.guild_id());
    let member = Own(visit.member.clone());
    let changed = role_catch_up::change(visit.engine(), member, JsonBody(body));
    let resync = match read_answer_or_why::<RoleResync>(changed).await {
        Ok(resync) => resync,
        Err(refusal) => return Ok(refused(&request, told(refusal), &here).await),
    };
    let part = Resync::of(&resync);
    Ok(part_or_page(&visit, request, RESYNC, part, &here))
}

/// `GET /leveling/progression/resync-progress`, asked again while it runs.
pub async fn read_resync(visit: Visit, request: Page) -> Result<Response, Failure> {
    let Some(resync) = read_resync_now(&visit).await else {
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
