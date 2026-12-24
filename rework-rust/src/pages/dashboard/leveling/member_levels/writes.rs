//! What the page changes. The bot saves the settings: a new curve gives the members
//! other levels, and their roles with them. It also makes the channel and gives the
//! roles; the rewards and the bonus of the clan are written here.
use runique::{
    axum::extract::rejection::PathRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    Asked, InPath, Loaded, MODULE, PATH, Refused, Tab,
    announcements::{self, Announcements},
    answer::{Answer, Clans, RoleResync},
    gains::{self, Multipliers},
    import, load,
    presets::{self, LevelUpChannel},
    progression::{self, Resync, Rewards},
    show, tab_in,
};
use crate::{
    bot::relay::Refusal,
    common::{request::JsonBody, response::Failure},
    formulaires::leveling::{
        LevelPreset, LevelSteps, LevelUpMessage, RoleMultiplier, RoleReward, XpGains,
    },
    guild::{access::Own, leveling::role_rewards, modules::switch},
    pages::dashboard::leveling::clans::change_settings,
    pages::dashboard::shared::{
        form_choices,
        htmx_forms::{
            check_action, is_from_htmx, refused, saved, saying, saying_failed, why_refused,
        },
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        route_answers::{path_with, read_answer_or_why},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const CHANNEL_FIELDS: &str = "pages/dashboard/leveling/_level_up_fields.html";
const CHANNEL_CARD: &str = "pages/dashboard/leveling/_level_up_channel.html";
const MULTIPLIERS: &str = "pages/dashboard/leveling/_xp_multipliers.html";
const REWARDS: &str = "pages/dashboard/leveling/_level_rewards.html";
const RESYNC: &str = "pages/dashboard/leveling/_level_role_resync.html";

/// A part of a tab, drawn alone.
#[derive(Serialize)]
struct PartOfTab<T> {
    shown: T,
    address: String,
    /// Only who may change the part has it drawn again.
    may_manage: bool,
    text: Texts,
}

impl<T> PartOfTab<T> {
    fn new(visit: &Visit, shown: T) -> Self {
        Self {
            shown,
            address: link_to(visit.guild_id(), PATH),
            may_manage: true,
            text: texts(super::texts::TEXTS),
        }
    }
}

/// `POST /leveling` and `POST /leveling/{tab}`: the form of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let here = tab.address(visit.guild_id());
    if tab == Tab::Import {
        return import::run(&visit, request, &here).await;
    }
    let mut boost = None;
    let sent = match tab {
        Tab::Presets => match preset_in(&request).await {
            Ok(settings) => Ok(settings),
            Err(failure) => return Ok(refused(&request, failure, &here).await),
        },
        Tab::Gains => {
            let form = request.form::<XpGains>(XpGains::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => Ok(form.into_form().settings()),
                Err(form) => Err(Refused::Gains(form)),
            }
        }
        Tab::Progression => {
            let form = request.form::<LevelSteps>(LevelSteps::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => {
                    let form = form.into_form();
                    boost = form.boost();
                    Ok(form.settings())
                }
                Err(form) => Err(Refused::Steps(form)),
            }
        }
        Tab::Announcements => {
            let form = request.form::<LevelUpMessage>(LevelUpMessage::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => Ok(form.into_form().settings()),
                Err(form) => Err(Refused::Announcement(form)),
            }
        }
        Tab::Leaderboard | Tab::Import => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let sent = match sent {
        Ok(sent) => sent,
        Err(form) => {
            let Some(loaded) = load(&engine, &visit).await? else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            let asked = Asked::default();
            return Ok(show(&visit, request, tab, &asked, loaded, Some(form)).await);
        }
    };
    let mut answer = change(&visit, sent).await;
    if let (Ok(_), Some(boost)) = (&answer, boost)
        && let Err(refusal) = change_boost(&visit, boost).await
    {
        answer = Err(refusal);
    }
    let answer = match answer {
        Ok(answer) => answer,
        Err(refusal) => return Ok(refused(&request, told(refusal), &here).await),
    };
    let said = said_of(&answer);
    done(&engine, &visit, request, tab, said).await
}

/// The settings of the preset picked.
async fn preset_in(request: &Page) -> Result<Map<String, Value>, Failure> {
    let form = request.form::<LevelPreset>(LevelPreset::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(presets::settings_of(form.into_form().picked()).unwrap_or_default()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// `PATCH /leveling`: only what is sent changes.
async fn change(visit: &Visit, sent: Map<String, Value>) -> Result<Value, Refusal> {
    let sent = Value::Object(sent);
    visit.send_to_bot(Method::PATCH, PATH, &sent).await
}

/// The bonus of the clan that won the season, once it is another one.
async fn change_boost(visit: &Visit, sent: Map<String, Value>) -> Result<(), Refusal> {
    let Some(saved) = visit.ask_bot::<Clans>("/clans").await else {
        return Err(StatusCode::BAD_GATEWAY.into());
    };
    let is_same = sent["clanRewardXpBoost"].as_bool() == Some(saved.clan_reward_xp_boost)
        && sent["clanRewardXpBoostRate"].as_f64() == Some(saved.clan_reward_xp_boost_rate);
    if is_same {
        return Ok(());
    }
    change_settings(visit, sent).await
}

/// How many levels the new curve moved, or that it couldn't: the second is an
/// error.
fn said_of(answer: &Value) -> Option<Result<String, String>> {
    let resynced = answer.get("resynced")?;
    match resynced.as_i64() {
        None => Some(Err(text("lv_toast_resync_failed"))),
        Some(1) => Some(Ok(text("lv_toast_resynced_one"))),
        Some(count) if count > 1 => {
            let count = number(count);
            Some(Ok(text_with("lv_toast_resynced", &[("count", &count)])))
        }
        Some(_) => None,
    }
}

/// The page as it is once it is written.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    said: Option<Result<String, String>>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        match said {
            Some(Ok(said)) => {
                success!(request.notices => said);
            }
            Some(Err(why)) => {
                error!(request.notices => why);
            }
            None => {}
        }
        return Ok(Redirect::to(&tab.address(visit.guild_id())).into_response());
    }
    let Some(loaded) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = show(visit, request, tab, &Asked::default(), loaded, None).await;
    Ok(match said {
        Some(Ok(said)) => saying(part, &said),
        Some(Err(why)) => saying_failed(part, &why),
        None => saved(part),
    })
}

/// `POST /leveling/module/resume`: the module is on, but its settings say
/// otherwise. The bot puts them right.
pub async fn resume(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/modules/{MODULE}");
    let body = json!({ "status": "active" });
    let answer = match visit.send_to_bot(Method::PUT, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let here = Tab::Presets.address(visit.guild_id());
            return Ok(refused(&request, told(refusal), &here).await);
        }
    };
    switch::record_answer(&engine, &visit.member, answer).await?;
    // The button is over every tab: the address says which one.
    let tab = Tab::named(request.get_query("tab"));
    done(&engine, &visit, request, tab, None).await
}

/// What the part of a tab reads, or its answer when nothing can be read.
async fn loaded_with_answer(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    here: &str,
) -> Result<Result<Answer, Response>, Failure> {
    let Some(Loaded { answer, .. }) = load(engine, visit).await? else {
        return Ok(Err(StatusCode::NOT_FOUND.into_response()));
    };
    Ok(match answer {
        Some(answer) => Ok(answer),
        None => {
            let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("sea_load_error"));
            Err(refused(request, failure, here).await)
        }
    })
}

/// The part `template` for htmx, else the page it is in.
fn part_or_page<T: Serialize>(
    visit: &Visit,
    request: Page,
    template: &str,
    shown: T,
    here: &str,
) -> Response {
    if !is_from_htmx(&request.headers) {
        return Redirect::to(here).into_response();
    }
    let part = PartOfTab::new(visit, shown);
    render_page(request, template, None, "levels", &part)
}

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
    Ok(saying(part, &text("lv_channel_created")))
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
    Ok(saying(part, &text("lv_channel_created")))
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
        saying(part, &text("lv_toast_reward_added"))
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

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}
