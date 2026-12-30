//! `POST /marketplace/listings/{listing_id}/withdraw`: the staff takes a listing off the
//! market, even with a bid on it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use runique::sea_orm::TransactionTrait;

use super::{
    JOURNAL, MARKET_BLOCK, MODULE, check_right,
    closing::{cancel, give_back, refund},
    enter,
    notices::{self, News, Notice},
    refused,
};
use base_bot::told::after_write::tell_site;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_settings::marketplace_listing::{Entity, ListingStatus};
use guild_core::{access::Own, journal, network::data_server_of};

pub const LONGEST_REASON: usize = 300;

#[derive(Deserialize)]
pub struct ListingInPath {
    listing_id: String,
}

/// What the staff wrote, `None` for nothing.
fn reason_in(sent: &Value) -> Option<String> {
    let reason = cut_text(sent.get("reason")?.as_str()?.trim(), LONGEST_REASON);
    (!reason.is_empty()).then(|| reason.to_string())
}

pub async fn withdraw(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListingInPath { listing_id }): Path<ListingInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = enter(db, &member).await?;
    let moderates = sections.may_moderate(MODULE, member.access.can_moderate());
    check_right(&member, moderates)?;
    let reason = reason_in(&body);
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;

    let closed = || {
        refused(
            StatusCode::CONFLICT,
            "mar_listing_closed",
            "mar_listing_closed",
        )
    };
    let transaction = db.begin().await?;
    let listing = search!(Entity =>
        Id eq listing_id.as_str(),
        GuildId eq data_id.as_str(),
        Status eq ListingStatus::Active)
    .into_select()
    .one(&transaction)
    .await?
    .ok_or_else(closed)?;
    // Ended before anything moves: two clicks would otherwise give the item back twice.
    if !cancel(&transaction, &listing).await? {
        return Err(closed());
    }
    let is_refunded = refund(&transaction, &listing).await?;
    give_back(&transaction, &listing).await?;
    transaction.commit().await?;

    tell_site(guild_id, MARKET_BLOCK);
    let details = format!(
        "Annonce {} de {}. Motif : {}.",
        listing.id,
        listing.seller_id,
        reason.as_deref().unwrap_or("aucun")
    );
    let lost = is_refunded.then(|| Notice {
        listing: listing.clone(),
        item_name: None,
        news: News::BidLost,
    });
    let removed = Notice {
        listing,
        item_name: None,
        news: News::Removed(reason),
    };
    let told = lost.into_iter().chain([removed]).collect();
    notices::tell(db, guild_id, &data_id, told);
    journal::note_by_hand(db, &member, JOURNAL, "Annonce du marché retirée", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
