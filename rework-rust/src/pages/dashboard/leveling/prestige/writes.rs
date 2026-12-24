//! What the page changes. The settings, the events and the role of a tier are
//! written here; the bot makes the roles and the channel, gives the roles, and
//! moves the points of the members, which it announces.
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    Asked, InPath, Loaded, Refused, Tab,
    announcements::{self, Place},
    answer::{Overview, RoleSync},
    events, load, presets, show, tab_in,
    tier_roles::{self, Sync, TierRoles},
};
use crate::{
    bot::relay::Refusal,
    common::{request::JsonBody, response::Failure},
    formulaires::prestige::{
        AnnouncementPlace, MemberPoints, PointGains, RankingEvent, RankingPreset, TierLadder,
        TierMessages, TierRoleLink, TierRoleSwitches,
    },
    guild::{
        access::Own,
        prestige::{
            change_settings, events as event_routes, inactivity_decay, tier_roles as links,
        },
    },
    pages::dashboard::shared::{
        form_choices,
        htmx_forms::{
            check_action, is_from_htmx, refused, saved, saying, saying_failed, why_refused,
        },
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        route_answers::{path_with, read_answer, read_answer_or_why},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const PLACE: &str = "pages/dashboard/leveling/_prestige_announce_place.html";
const TIER_ROLES: &str = "pages/dashboard/leveling/_prestige_tier_roles.html";
const ROLE_SYNC: &str = "pages/dashboard/leveling/_prestige_role_sync.html";
const DECAY: &str = "pages/dashboard/leveling/_prestige_decay_preview.html";

/// A part of a tab, drawn alone.
#[derive(Serialize)]
struct PartOfTab<T> {
    shown: T,
    address: String,
    may_manage: bool,
    text: Texts,
}

/// `POST /prestige` and `POST /prestige/{tab}`: the form of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let here = tab.address(visit.guild_id());
    if tab == Tab::Events {
        return add_event(&engine, &visit, request).await;
    }
    let loaded = match loaded_with_answer(&engine, &visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let sent = match tab {
        Tab::Home => match preset_in(&request).await {
            Ok(settings) => Ok(settings),
            Err(failure) => return Ok(refused(&request, failure, &here).await),
        },
        Tab::Gains => {
            let form = request.form::<PointGains>(PointGains::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => Ok(form.into_form().settings()),
                Err(form) => Err(Refused::Gains(form)),
            }
        }
        Tab::Ladder => {
            let form = request.form::<TierLadder>(TierLadder::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => Ok(form.into_form().settings()),
                Err(form) => Err(Refused::Ladder(form)),
            }
        }
        Tab::Announcements => {
            let form = request.form::<TierMessages>(TierMessages::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => Ok(form.into_form().settings()),
                Err(form) => Err(Refused::Messages(form)),
            }
        }
        Tab::Events | Tab::Leaderboard => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    let sent = match sent {
        Ok(sent) => sent,
        Err(form) => return show(&engine, &visit, request, tab, &asked, loaded, Some(form)).await,
    };
    let retiered = match &loaded.overview {
        Some(overview) => change(&engine, &visit, overview, sent).await,
        None => Ok(0),
    };
    let retiered = match retiered {
        Ok(retiered) => retiered,
        Err(failure) => return Ok(refused(&request, failure, &here).await),
    };
    let said = (retiered > 0).then(|| {
        let count = number(retiered);
        text_with("prg_saved_retiered", &[("count", &count)])
    });
    done(&engine, &visit, request, tab, &asked, said).await
}

/// The settings of the preset picked.
async fn preset_in(request: &Page) -> Result<Map<String, Value>, Failure> {
    let form = request.form::<RankingPreset>(RankingPreset::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(presets::settings_of(form.into_form().picked()).unwrap_or_default()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// What the page reads, or its answer when the bot gives none: nothing can then
/// be compared with what is saved.
async fn loaded_with_answer(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    here: &str,
) -> Result<Result<Loaded, Response>, Failure> {
    let Some(loaded) = load(engine, visit).await? else {
        return Ok(Err(StatusCode::NOT_FOUND.into_response()));
    };
    if loaded.overview.is_some() {
        return Ok(Ok(loaded));
    }
    let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("prg_load_error"));
    Ok(Err(refused(request, failure, here).await))
}

/// Saves what `sent` changes; gives how many members it moved to another tier.
async fn change(
    engine: &AEngine,
    visit: &Visit,
    overview: &Overview,
    sent: Map<String, Value>,
) -> Result<i64, Failure> {
    let changes = overview.config.changes(sent);
    if changes.is_empty() {
        return Ok(0);
    }
    let answer = change_settings::apply(engine, &visit.member, &Value::Object(changes)).await?;
    Ok(answer["retiered"].as_i64().unwrap_or(0))
}

/// The page as it is once it is written.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&tab.address(visit.guild_id())).into_response());
    }
    let Some(loaded) = load(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = show(engine, visit, request, tab, asked, loaded, None).await?;
    Ok(match said {
        Some(said) => saying(part, &said),
        None => saved(part),
    })
}

/// A new event. Its window stays open when it is refused, with what it holds.
async fn add_event(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let here = Tab::Events.address(visit.guild_id());
    let form = request.form::<RankingEvent>(RankingEvent::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(_) => return Ok(refused(&request, not_saved(), &here).await),
    };
    let written = |name: &str| form.cleaned::<String>(name);
    let name = written("name").unwrap_or_default();
    let event = json!({
        "type": written("kind"),
        // Without a name, the form gave it its kind.
        "name": events::usual_name(&name).unwrap_or(&name),
        "multiplier": form.cleaned::<f64>("multiplier"),
        "durationMinutes": form.cleaned::<f64>("durationMinutes"),
        "announceChannelId": written("announce_channel_id").filter(|id| !id.is_empty()),
    });
    let added = read_answer_or_why::<Value>(async {
        event_routes::add(visit.engine(), Own(visit.member.clone()), JsonBody(event)).await
    })
    .await;
    if added.is_err() {
        return Ok(refused(&request, not_saved(), &here).await);
    }
    let said = Some(text("prg_event_created"));
    done(engine, visit, request, Tab::Events, &Asked::default(), said).await
}

/// `POST /prestige/evenements/{event_id}/cancel`.
pub async fn cancel_event(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let event = request.get_path("event_id").unwrap_or_default().to_string();
    let cancelled = read_answer_or_why::<Value>(async {
        event_routes::cancel(
            visit.engine(),
            Own(visit.member.clone()),
            path_with("event_id", &event)?,
        )
        .await
    })
    .await;
    if cancelled.is_err() {
        let here = Tab::Events.address(visit.guild_id());
        return Ok(refused(&request, not_saved(), &here).await);
    }
    let said = Some(text("prg_event_cancelled"));
    done(
        &engine,
        &visit,
        request,
        Tab::Events,
        &Asked::default(),
        said,
    )
    .await
}

/// `POST /prestige/annonces/place`: the channel or a switch, as it is picked.
pub async fn save_place(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<AnnouncementPlace>(AnnouncementPlace::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Some(form.into_form().settings()),
        Err(_) => None,
    };
    let is_saved = save_picked(&engine, &visit, sent).await;
    let said = Some(text("prg_saved"));
    show_place(&engine, &visit, request, is_saved, said).await
}

/// `POST /prestige/annonces/channel`: the bot makes the channel and picks it.
pub async fn create_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let created = visit
        .send_to_bot(Method::POST, "/ranked/announce-channel", &json!({}))
        .await;
    if let Err(refusal) = created {
        let here = Tab::Announcements.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let said = text("prg_announce_created");
    show_place(&engine, &visit, request, true, Some(said)).await
}

/// Saves a setting picked in place; `false` when it couldn't be.
async fn save_picked(engine: &AEngine, visit: &Visit, sent: Option<Map<String, Value>>) -> bool {
    let (Some(sent), Some(overview)) = (sent, visit.ask_bot::<Overview>("/ranked").await) else {
        return false;
    };
    match change(engine, visit, &overview, sent).await {
        Ok(_) => true,
        Err(failure) => {
            // Its cause goes in the logs.
            drop(failure.into_response());
            false
        }
    }
}

async fn show_place(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_saved: bool,
    said: Option<String>,
) -> Result<Response, Failure> {
    let here = Tab::Announcements.address(visit.guild_id());
    let loaded = match loaded_with_answer(engine, visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let channels = form_choices::text_channels(visit).await;
    let place = loaded
        .overview
        .as_ref()
        .map(|overview| announcements::load_place(overview, channels, &request));
    let part: PartOfTab<Option<Place>> = PartOfTab {
        shown: place,
        address: link_to(visit.guild_id(), super::PATH),
        may_manage: loaded.may_manage,
        text: texts(super::texts::TEXTS),
    };
    Ok(told_of(request, PLACE, &part, is_saved, said, &here).await)
}

/// `POST /prestige/echelle/switches`: whether the tiers give their role.
pub async fn save_switches(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<TierRoleSwitches>(TierRoleSwitches::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Some(form.into_form().settings()),
        Err(_) => None,
    };
    let is_saved = save_picked(&engine, &visit, sent).await;
    let said = Some(text("prg_saved"));
    show_roles(&engine, &visit, request, is_saved, said).await
}

/// `POST /prestige/echelle/roles/{tier_key}`: the role of a tier, or none.
pub async fn link_role(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tier = request.get_path("tier_key").unwrap_or_default().to_string();
    let form = request.form::<TierRoleLink>(TierRoleLink::NAME);
    let is_saved = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let role = form.role().map(str::to_string);
            read_answer_or_why::<Value>(async {
                let (engine, member) = (visit.engine(), Own(visit.member.clone()));
                let tier = path_with("tier_key", &tier)?;
                match role {
                    Some(role) => {
                        let body = JsonBody(json!({ "roleId": role }));
                        links::link(engine, member, tier, body).await
                    }
                    None => links::unlink(engine, member, tier).await,
                }
            })
            .await
            .is_ok()
        }
        Err(_) => false,
    };
    let said = Some(text("prg_saved"));
    show_roles(&engine, &visit, request, is_saved, said).await
}

/// `POST /prestige/echelle/{deed}`, all at the bot: `provision` makes the roles
/// the tiers lack, `delete` removes those of all the tiers, `sync` gives them to
/// the members, `stop` stops doing so, and `decay` takes the points of the
/// members who are away.
pub async fn change_roles(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (method, path, body) = match request.get_path("deed") {
        Some("provision") => (Method::POST, "/ranked/tier-roles/provision", json!({})),
        Some("delete") => (Method::DELETE, "/ranked/tier-roles", json!({})),
        Some("sync") => (Method::POST, "/ranked/tier-roles/sync", json!({})),
        Some("stop") => (
            Method::POST,
            "/ranked/tier-roles/sync",
            json!({ "stop": true }),
        ),
        Some("decay") => (Method::POST, "/ranked/decay/run", json!({})),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let said = match visit.send_to_bot(method, path, &body).await {
        Ok(answer) => said_of(&deed, &answer),
        Err(refusal) if refusal.is_unanswered() => Err(refusal_texts::why(refusal)),
        Err(_) if deed == "decay" => Err(text("prg_save_error")),
        // It says why in one word.
        Err(refusal) => Err(tier_roles::reason_of(refusal.message.as_deref())),
    };
    let said = match said {
        Ok(said) => said,
        Err(why) => {
            let here = Tab::Ladder.address(visit.guild_id());
            let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
            return Ok(refused(&request, failure, &here).await);
        }
    };
    show_roles(&engine, &visit, request, true, said).await
}

/// What to say of what the bot did, or why it didn't.
fn said_of(deed: &str, answer: &Value) -> Result<Option<String>, String> {
    let count = |name: &str| answer[name].as_i64().unwrap_or(0);
    let filled = |text: &str, names: &[&str]| {
        let counts: Vec<(&str, String)> = names
            .iter()
            .map(|name| (*name, count(name).to_string()))
            .collect();
        let counts: Vec<(&str, &str)> = counts
            .iter()
            .map(|(name, count)| (*name, count.as_str()))
            .collect();
        text_with(text, &counts)
    };
    Ok(match deed {
        "provision" if count("created") > 0 => {
            Some(filled("prg_roles_created", &["created", "kept"]))
        }
        "provision" => Some(text("prg_roles_created_none")),
        "delete" if count("failed") > 0 => {
            Some(filled("prg_roles_deleted_partial", &["deleted", "failed"]))
        }
        "delete" => Some(filled("prg_roles_deleted", &["deleted"])),
        "sync" => {
            let error = answer["error"].as_str();
            if error.is_some() && answer["started"].as_bool() != Some(true) {
                return Err(tier_roles::reason_of(error));
            }
            Some(text("prg_roles_sync_started"))
        }
        "decay" => Some(filled("prg_decay_ran", &["affected", "rpLost"])),
        _ => None,
    })
}

async fn show_roles(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_saved: bool,
    said: Option<String>,
) -> Result<Response, Failure> {
    let here = Tab::Ladder.address(visit.guild_id());
    let loaded = match loaded_with_answer(engine, visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let roles = form_choices::roles(visit).await;
    let tiers = loaded
        .overview
        .as_ref()
        .map(|overview| tier_roles::load(overview, roles.as_deref(), &request));
    let part: PartOfTab<Option<TierRoles>> = PartOfTab {
        shown: tiers,
        address: link_to(visit.guild_id(), super::PATH),
        may_manage: loaded.may_manage,
        text: texts(super::texts::TEXTS),
    };
    Ok(told_of(request, TIER_ROLES, &part, is_saved, said, &here).await)
}

/// The part `template` for htmx, else the page it is in, with what to say.
async fn told_of<T: Serialize>(
    request: Page,
    template: &str,
    part: &PartOfTab<T>,
    is_saved: bool,
    said: Option<String>,
    here: &str,
) -> Response {
    let failed = (!is_saved).then(|| text("prg_save_error"));
    let said = said.filter(|_| is_saved);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        if let Some(why) = failed {
            error!(request.notices => why);
        }
        return Redirect::to(here).into_response();
    }
    let fragment = render_page(request, template, None, "prestige", part);
    match (failed, said) {
        (Some(why), _) => saying_failed(fragment, &why),
        (None, Some(said)) => saying(fragment, &said),
        (None, None) => fragment,
    }
}

/// `GET /prestige/echelle/sync-progress`: how far the pass that gives the roles went,
/// asked again while it runs. The whole part comes back once it is over.
pub async fn read_sync(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(sync) = visit.ask_bot::<RoleSync>("/ranked/tier-roles/sync").await else {
        // Asked again later.
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    if sync.running {
        let part = PartOfTab {
            shown: Sync::of(&sync),
            address: link_to(visit.guild_id(), super::PATH),
            may_manage: true,
            text: texts(super::texts::TEXTS),
        };
        return Ok(render_page(request, ROLE_SYNC, None, "prestige", &part));
    }
    let mut part = show_roles(&engine, &visit, request, true, None).await?;
    let headers = part.headers_mut();
    headers.insert("hx-retarget", HeaderValue::from_static("#tier-roles"));
    // Stopped on the way: there is nothing to sum up.
    if sync.pending == 0 || sync.done < sync.pending {
        return Ok(part);
    }
    let updated = number(sync.updated);
    if sync.failed == 0 {
        let said = text_with("prg_roles_sync_finished", &[("updated", &updated)]);
        return Ok(saying(part, &said));
    }
    let said = text_with(
        "prg_roles_sync_finished_partial",
        &[("updated", &updated), ("failed", &number(sync.failed))],
    );
    Ok(saying_failed(part, &said))
}

/// `inactivity_decay::read`, as this page reads it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decay {
    affected: i64,
    rp_lost: i64,
}

/// `GET /prestige/echelle/decay-preview`: what the next pass would take.
pub async fn preview_decay(visit: Visit, request: Page) -> Result<Response, Failure> {
    let decay = read_answer::<Decay>(async {
        inactivity_decay::read(visit.engine(), Own(visit.member.clone())).await
    })
    .await;
    let Some(decay) = decay else {
        let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("prg_load_error"));
        let here = Tab::Ladder.address(visit.guild_id());
        return Ok(refused(&request, failure, &here).await);
    };
    let said = text_with(
        "prg_decay_preview",
        &[
            ("affected", &decay.affected.to_string()),
            ("rpLost", &decay.rp_lost.to_string()),
        ],
    );
    Ok(render_page(request, DECAY, None, "said", &said))
}

/// `POST /prestige/classement/{user_id}/adjust`: gives points to a member, or
/// takes some. What is asked of the ranking stays in the address.
pub async fn adjust_points(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let here = Tab::Leaderboard.address(visit.guild_id());
    let member = request.get_path("user_id").unwrap_or_default().to_string();
    let form = request.form::<MemberPoints>(MemberPoints::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let mut body = json!({ "delta": form.delta() });
    if !form.reason().is_empty() {
        body["reason"] = json!(form.reason());
    }
    let path = format!("/ranked/members/{}/adjust", urlencoding::encode(&member));
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &body).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let said = text("prg_member_adjusted");
    done(
        &engine,
        &visit,
        request,
        Tab::Leaderboard,
        &asked,
        Some(said),
    )
    .await
}

/// What the page says of an event, whatever the reason.
fn not_saved() -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text("prg_save_error"))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}
