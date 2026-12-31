//! `/ping`: how long Discord takes to answer the bot
//! (`apps/bot/src/commands/utility/ping.ts`).
use std::time::Instant;

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::{calls::CommandCall, latency},
};

pub async fn ping(call: &CommandCall) -> Result<(), Failed> {
    let asked = Instant::now();
    call.answer_later().await?;
    let round_trip = asked.elapsed().as_millis().to_string();
    let latency = latency::mean_in_ms().to_string();
    let values = [
        ("roundTrip", round_trip.as_str()),
        ("wsLatency", latency.as_str()),
    ];
    let details = said_with(call.lang, "ping_details", &values);
    let embed = embeds::success(call.lang, &said(call.lang, "ping_pong"), details).await;
    call.edit_answer(&Message::embed(embed)).await
}
