//! What the page writes. Its buttons send the tab they are in and what it is
//! filtered by (`Place`): the page comes back as it was.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{
    Asked, Tab,
    settings::{gather_linked_sanctions, linked_sanction_switches},
    show,
};
use base_web::response::Failure;
use dashboard_frame::{
    security::answers::{from_bot, show_page_again},
    visit::member_visit::{OwnVisit, Visit},
};
use forms_settings_cards::{Kind, Setting};
use guild_members::double_accounts;
use page_regulation::identity_writes;
use page_settings_cards::read_sent;
use tools::{
    answers::route_answers::query_in,
    forms::htmx_forms::{
        check_action, check_token, is_from_htmx, leaving_for, moved_to, refused, saved_form,
        sent_field, with_failure_message,
    },
    writing::translated_texts::{text, text_with},
};

/// `POST /security/accounts/links/{link_id}/{change}`: `confirm` it, `reject` it or
/// `remove` it.
pub async fn change_link(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (db, member) = (&engine.db, &visit.member);
    let change = request.get_path("change").unwrap_or_default().to_string();
    match change.as_str() {
        "confirm" | "reject" => double_accounts::check_link_decision(db, member).await?,
        "remove" => double_accounts::check_link_removal(db, member).await?,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    }
    let id = request.get_path("link_id").unwrap_or_default().to_string();
    let (written, said) = match (check_action(&request).await, change.as_str()) {
        (Err(why), _) => (Err(why), ""),
        (Ok(()), "remove") => (
            double_accounts::remove(&engine, member, &id).await,
            "da_link_deleted",
        ),
        (Ok(()), change) => (
            double_accounts::decide(&engine, member, &id, change == "confirm").await,
            "da_status_updated",
        ),
    };
    let written = written.map(|()| Some(text(said)));
    answer(&engine, &visit, request, written).await
}

/// `POST /security/accounts/detections/{user_id}/{decision}`: `link` the member with
/// `altUserId`, or `dismiss` the detection.
pub async fn decide_detection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    double_accounts::check_detection_decision(&engine.db, member).await?;
    let decision = request.get_path("decision").unwrap_or_default().to_string();
    let id = request.get_path("user_id").unwrap_or_default().to_string();
    let written = match (check_action(&request).await, decision.as_str()) {
        (Err(why), _) => Err(why),
        (Ok(()), "link") => {
            let other = sent_field(&request, "altUserId");
            double_accounts::link_detected(&engine, member, &id, other)
                .await
                .map(|()| Some(text("da_linked_success")))
        }
        // From the list, the text that lets it be cancelled has said it already.
        (Ok(()), "dismiss") => double_accounts::dismiss(&engine, member, &id)
            .await
            .map(|()| {
                (sent_field(&request, "from") == "report").then(|| text("da_detection_dismissed"))
            }),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written).await
}

/// `POST /security/accounts/scan`: the bot goes through the members Discord gives
/// it, and checks who may ask for it.
pub async fn scan_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Scanned {
        scanned_count: u64,
        flagged_count: u64,
    }
    let days = sent_field(&request, "thresholdDays").parse::<u32>().ok();
    let body = json!({ "thresholdDays": days });
    let scanned = match check_token(&request) {
        Ok(()) => ask_bot(&visit, Method::POST, "/detections/scan", &body).await,
        Err(why) => Err(why),
    };
    let said = scanned.map(|scanned| {
        let Scanned {
            scanned_count,
            flagged_count,
        } = serde_json::from_value(scanned).ok()?;
        Some(text_with(
            "da_scan_done",
            &[
                ("scanned", &scanned_count.to_string()),
                ("flagged", &flagged_count.to_string()),
            ],
        ))
    });
    answer(&engine, &visit, request, said).await
}

/// `POST /security/accounts/telemetry`: keeps the messages from now on. It starts
/// with those already on Discord, which only the bot reads.
pub async fn keep_messages(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let body = json!({ "enabled": true });
    let path = "/message-logs/config";
    let kept = match check_action(&request).await {
        Ok(()) => ask_bot(&visit, Method::PATCH, path, &body).await,
        Err(why) => Err(why),
    };
    let said = kept.map(|_| Some(text("da_telemetry_on")));
    answer(&engine, &visit, request, said).await
}

/// Asks the bot, once what was sent is checked.
async fn ask_bot(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    visit
        .send_to_bot(method, path, body)
        .await
        .map_err(from_bot)
}

/// `POST /security/accounts/config`: the roles, the automatic detection and what a
/// sanction does to the linked accounts.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    if request.get_path("tab") != Some(Tab::CONFIG.0) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let asked = [
        ("validationRoleId", Kind::Text),
        ("sanctionRoleId", Kind::Text),
        ("dsRoleId", Kind::Text),
        ("autoDetectionEnabled", Kind::Switch),
    ];
    let asked = asked.map(|(name, kind)| Setting {
        name: name.to_string(),
        kind,
    });
    let switches = linked_sanction_switches().map(|name| Setting {
        name,
        kind: Kind::Switch,
    });
    let page = Tab::CONFIG.address(visit.guild_id());
    let asked = asked.into_iter().chain(switches).collect();
    let mut settings = match read_sent(&request, [], asked).await {
        Ok(settings) => settings,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    gather_linked_sanctions(&mut settings);
    if !double_accounts::settings::change(&engine, &visit.member, settings).await? {
        let why = Failure::refused(StatusCode::NOT_FOUND, &text("save_failed"));
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("da_config_updated"), &page).await);
    }
    let parts = show(&engine, &visit, request, Tab::CONFIG, Asked::default()).await?;
    Ok(saved_form(parts))
}

/// `POST /security/accounts/verification/save`: the identity check, with what the warns
/// trigger.
pub async fn save_identity(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let page = Tab::VERIFICATION.address(visit.guild_id());
    if let Err(why) = identity_writes::save(&engine, &visit, &request, true).await {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("da_verif_updated"), &page).await);
    }
    let parts = show(
        &engine,
        &visit,
        request,
        Tab::VERIFICATION,
        Asked::default(),
    )
    .await?;
    Ok(with_failure_message(parts, &text("da_verif_updated")))
}

/// `POST /security/accounts/verification/deploy`: the bot posts the message with its
/// button, nothing changes on the page.
pub async fn deploy_identity(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let page = Tab::VERIFICATION.address(visit.guild_id());
    if let Err(why) = identity_writes::deploy(&visit, &request).await {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("da_embed_sent"), &page).await);
    }
    let answer = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(answer, &text("da_embed_sent")))
}

/// The tab the button is in, and what it is filtered by.
struct Place {
    tab: Tab,
    asked: Asked,
}

impl Place {
    fn of(request: &Page) -> Self {
        let asked = query_in::<Asked>(&format!("/?{}", sent_field(request, "asked")));
        Self {
            tab: Tab::named(sent_field(request, "tab")),
            asked: asked.map(|Query(asked)| asked).unwrap_or_default(),
        }
    }

    fn address(&self, guild_id: &str) -> String {
        self.asked.address(&self.tab.address(guild_id))
    }
}

/// The page once it is written, saying what there is to say, or why it is refused.
/// The report isn't open any more.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Option<String>, Failure>,
) -> Result<Response, Failure> {
    let place = Place::of(&request);
    let page = place.address(visit.guild_id());
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    // The script of the identity check only reads the page as it opens.
    if !is_from_htmx(&request.headers) || place.tab == Tab::VERIFICATION {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &page));
    }
    let parts = show(engine, visit, request, place.tab, place.asked).await?;
    let parts = moved_to(parts, &page);
    Ok(match said {
        Some(said) => with_failure_message(parts, &said),
        None => parts,
    })
}
