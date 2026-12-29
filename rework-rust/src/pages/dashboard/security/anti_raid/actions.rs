//! What the buttons of the anti-raid do at once. The bot keeps the images in its memory:
//! what is about them goes through it.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use super::{Asked, Saved, shield::switched, show};
use base_web::response::Failure;
use dashboard_frame::{
    security::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_shield_panel::ShieldPanel;
use guild_core::access::InGuild;
use guild_raid_protection::{
    emergency::{self, Lock},
    incidents,
    invites::{quarantine, request_decisions},
    jail, shield as shield_level,
};
use page_settings_cards::setting_text;
use tools::{
    forms::htmx_forms::{
        check_action, check_token, is_from_htmx, moved_to, refused, why_refused,
        with_failure_message,
    },
    writing::translated_texts::{text, text_with},
};

pub(super) use tools::forms::htmx_forms::sent_field;

/// `POST /security/anti-raid/shield/level`
pub async fn set_shield_level(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let level = sent_field(&request, "level").to_string();
    let changed = match check_action(&request).await {
        Ok(()) => {
            let level = level.parse().unwrap_or_default();
            shield_level::set_level(&engine, &visit.member, level).await
        }
        Err(why) => Err(why),
    };
    let done = changed.map(|changed| {
        let with_level = |name: &str| text_with(name, &[("level", &level)]);
        if changed.warnings.is_empty() {
            with_level("shc_level_applied")
        } else {
            let partly = with_level("shc_level_applied_partial");
            format!("{partly}\n{}", changed.warnings.join(","))
        }
    });
    answer(&engine, &visit, request, "detection", done).await
}

/// `POST /security/anti-raid/shield/panel`: in the channel picked, or in a new one
/// with `create`.
pub async fn publish_shield_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = publish(&engine, &visit, &request).await;
    answer(&engine, &visit, request, "detection", done).await
}

async fn publish(engine: &AEngine, visit: &Visit, request: &Page) -> Result<String, Failure> {
    let (chosen, said) = if sent_field(request, "create").is_empty() {
        let form = request.form::<ShieldPanel>(ShieldPanel::NAME);
        let form = match ValidationForm::try_form(form, request).await {
            Ok(form) => form,
            Err(form) => return Err(why_refused(form.forms())),
        };
        let channel = form.cleaned::<String>("shield_panel_channel_id");
        (Some(channel.unwrap_or_default()), "slp_published")
    } else {
        // The button of the same form, whose channel is then left empty.
        check_token(request)?;
        (None, "shc_channel_created_published")
    };
    shield_level::publish_panel(engine, &visit.member, chosen.as_deref()).await?;
    Ok(text(said))
}

/// `POST /security/anti-raid/shield/status`: the channel that shows the level.
pub async fn create_shield_status(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let created = match check_action(&request).await {
        Ok(()) => shield_level::create_status(&engine, &visit.member).await,
        Err(why) => Err(why),
    };
    let done = created.map(|_| text("shc_status_channel_created"));
    answer(&engine, &visit, request, "detection", done).await
}

/// `POST /security/anti-raid/emergency/{control}`: turns one of the switches of
/// emergency on or off.
pub async fn switch_emergency(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let control = request.get_path("control").unwrap_or_default();
    let is_on = sent_field(&request, "active") == "true";
    let Some(said) = switched(control, is_on) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let done = match check_action(&request).await {
        Ok(()) => switch(&engine, &visit.member, control, is_on).await,
        Err(why) => Err(why),
    };
    let done = done.map(|()| said);
    answer(&engine, &visit, request, "detection", done).await
}

async fn switch(
    engine: &AEngine,
    member: &InGuild,
    control: &str,
    is_on: bool,
) -> Result<(), Failure> {
    let lock = match control {
        "raidmode" => {
            return emergency::switch_raid_mode(engine, member, is_on)
                .await
                .map(drop);
        }
        "invite-emergency" => {
            let switched = emergency::switch_invite_emergency(engine, member, is_on).await;
            return switched.map(drop);
        }
        "dmlock" => Lock::PrivateMessages,
        _ => Lock::Arrivals,
    };
    let switched = emergency::switch_lock(engine, member, lock, is_on, None).await;
    switched.map(drop)
}

/// `POST /security/anti-raid/jail/provision`: makes the role of the jail and its
/// channel, or puts them right.
pub async fn provision_jail(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = provision(&engine, &visit, &request).await;
    answer(&engine, &visit, request, "jail", done).await
}

async fn provision(engine: &AEngine, visit: &Visit, request: &Page) -> Result<String, Failure> {
    check_action(request).await?;
    let Some(settings) = Saved::read(visit).await else {
        let why = text("arx_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let is_missing = setting_text(&settings.answer.config, "jailChannelId").is_empty();
    let made = jail::set_up(engine, &visit.member, is_missing).await?;
    let count = made.channels_updated.to_string();
    Ok(text_with("ar_jail_role_ready", &[("count", &count)]))
}

/// `POST /security/anti-raid/reports/{report_id}`
pub async fn decide_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_resolved = sent_field(&request, "resolved") == "true";
    let report_id = request.get_path("report_id").unwrap_or_default();
    let decided = match check_action(&request).await {
        Ok(()) => incidents::decide(&engine, &visit.member, report_id, is_resolved).await,
        Err(why) => Err(why),
    };
    let said = if is_resolved {
        "ar_report_resolved"
    } else {
        "ar_report_rejected"
    };
    let done = decided.map(|_| text(said));
    answer(&engine, &visit, request, "queues", done).await
}

/// `POST /security/anti-raid/invite-requests/{request_id}`
pub async fn decide_invite(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_approved = sent_field(&request, "approved") == "true";
    let request_id = request.get_path("request_id").unwrap_or_default();
    let decided = match check_action(&request).await {
        Ok(()) => request_decisions::decide(&engine, &visit.member, request_id, is_approved).await,
        Err(why) => Err(why),
    };
    let said = if is_approved {
        "ar_invite_approved"
    } else {
        "ar_request_rejected"
    };
    let done = decided.map(|_| text(said));
    answer(&engine, &visit, request, "queues", done).await
}

/// `POST /security/anti-raid/lineage/{user_id}/quarantine`: those a member invited,
/// counted first, then touched with `apply`.
pub async fn quarantine_lineage(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_applied = sent_field(&request, "apply") == "true";
    let user_id = request.get_path("user_id").unwrap_or_default();
    let asked = quarantine::Asked {
        is_applied,
        ..Default::default()
    };
    let done = match check_action(&request).await {
        Ok(()) => quarantine::quarantine(&engine, &visit.member, user_id, asked).await,
        Err(why) => Err(why),
    };
    let outcome = match done {
        Ok(outcome) => outcome,
        Err(why) => return answer(&engine, &visit, request, "queues", Err(why)).await,
    };
    if is_applied {
        let applied = outcome.applied.to_string();
        let skipped = outcome.skipped.to_string();
        let counts = [("applied", applied.as_str()), ("skipped", &skipped)];
        let said = text_with("ar_quarantine_applied", &counts);
        return answer(&engine, &visit, request, "queues", Ok(said)).await;
    }
    let touched = Some(outcome.targets.len());
    let asked = Asked::sent(&request);
    show(&engine, &visit, request, "queues", asked, touched).await
}

/// Has the bot do what a button of `raid-actions` asks, at `path` of its anti-raid.
pub(super) async fn tell_bot(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    check_action(request).await?;
    pass_on(visit, method, path, body).await
}

/// The same for what another form sent, once it is checked.
pub(super) async fn pass_on(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    visit
        .send_to_bot(method, &format!("/raid-protection{path}"), body)
        .await
        .map_err(from_bot)
}

/// The identifier `name` of the address, for the address of the bot.
pub(super) fn id_in_path(request: &Page, name: &str) -> String {
    runique::urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

/// The page once a button of `tab` did what it had to, with what there is to say, if
/// anything.
pub(super) async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &'static str,
    done: Result<String, Failure>,
) -> Result<Response, Failure> {
    let asked = Asked::sent(&request);
    answer_at(engine, visit, request, tab, asked, done).await
}

/// The same for a button that opens something else of the tab.
pub(super) async fn answer_at(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &'static str,
    asked: Asked,
    done: Result<String, Failure>,
) -> Result<Response, Failure> {
    let page = asked.address(visit.guild_id(), tab);
    let said = match done {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        if !said.is_empty() {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&page).into_response());
    }
    // The first tab is also at the address of the page itself.
    let is_first = tab == "detection";
    let parts = show(engine, visit, request, tab, asked, None).await?;
    let parts = if is_first {
        parts
    } else {
        moved_to(parts, &page)
    };
    Ok(if said.is_empty() {
        parts
    } else {
        with_failure_message(parts, &said)
    })
}
