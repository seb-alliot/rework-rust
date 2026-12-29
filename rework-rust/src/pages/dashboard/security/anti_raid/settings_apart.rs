//! The cards that aren't saved with their tab: what everyone sees of the
//! moderation, and the invitation made from the page.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
    success,
};

use super::{PATH, actions::answer, saved_settings::Saved, settings};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use guild_raid_protection::{
    self as raid_protection,
    invites::new_invitation,
    transparency_channel::{self, Purpose},
};
use page_settings_cards::{Card, read_sent, settle_visible_parts};
use tools::{
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// The card of the transparency, nothing when its settings can't be read.
pub(super) async fn transparency(visit: &Visit, saved: &Saved) -> Option<Card> {
    let engine = visit.engine();
    let config = raid_protection::transparency::of_server(&engine.db, &visit.member).await;
    let config = config.ok()?;
    let page = link_to(visit.guild_id(), PATH);
    let mut cards = [settings::transparency(&config, &saved.places(), &page)];
    settle_visible_parts(&mut cards, &config);
    let [card] = cards;
    Some(card)
}

async fn saved_settings(visit: &Visit) -> Result<Saved, Failure> {
    Saved::read(visit).await.ok_or_else(|| {
        let why = text("arx_config_unavailable");
        Failure::refused(StatusCode::BAD_GATEWAY, &why)
    })
}

/// `POST /security/anti-raid/transparency/settings`
pub async fn save_transparency(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = save(&engine, &visit, &request).await;
    let done = done.map(|()| text("rsg_tr_saved"));
    answer(&engine, &visit, request, "scams", done).await
}

async fn save(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    let saved = saved_settings(visit).await?;
    let Some(card) = transparency(visit, &saved).await else {
        let why = text("arx_load_failed");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let sent = read_sent(request, [&card], Vec::new()).await?;
    raid_protection::transparency::change(engine, &visit.member, sent).await?;
    Ok(())
}

/// `POST /security/anti-raid/transparency/channel/{target}`: a channel only the bot
/// writes in, for the `recap` or for the public journal.
pub async fn create_public_channel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let target = request.get_path("target").unwrap_or_default();
    let Some(purpose) = Purpose::named(target) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let created = match check_action(&request).await {
        Ok(()) => transparency_channel::create(&engine, &visit.member, purpose).await,
        Err(why) => Err(why),
    };
    let done = created.map(|_| text("rsg_tr_created"));
    answer(&engine, &visit, request, "scams", done).await
}

/// `POST /security/anti-raid/invites/create`: makes the invitation. The form stays
/// filled, for another one alike.
pub async fn create_invitation(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let page = link_to(visit.guild_id(), &format!("{PATH}/invites"));
    let said = match invite(&visit, &request).await {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if is_from_htmx(&request.headers) {
        let nothing = StatusCode::NO_CONTENT.into_response();
        return Ok(with_failure_message(nothing, &said));
    }
    success!(request.notices => said);
    Ok(Redirect::to(&page).into_response())
}

async fn invite(visit: &Visit, request: &Page) -> Result<String, Failure> {
    let saved = saved_settings(visit).await?;
    let card = settings::invitation(&saved.places());
    let body = read_sent(request, [&card], Vec::new()).await?;
    let engine = visit.engine();
    let made = new_invitation::create(&engine.db, &visit.member, &Value::Object(body)).await?;
    Ok(text_with("arx_invite_create_done", &[("url", &made.url)]))
}
