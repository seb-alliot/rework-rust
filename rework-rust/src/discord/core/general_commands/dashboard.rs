//! `/dashboard`: where the dashboard is (`apps/bot/src/commands/utility/dashboard.ts`).
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component},
};
use base_settings::SETTINGS;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let url = SETTINGS.dashboard_url.as_str();
    let title = said(call.lang, "b2_dashboard_title");
    let details = said_with(call.lang, "b2_dashboard_desc", &[("url", url)]);
    let embed = Embed {
        footer: Some(embeds::asked_by(call)),
        ..embeds::info(call.lang, &title, details).await
    };
    let button = Button::link(url, said(call.lang, "b2_dashboard_button")).with_emoji("🌐");
    let message = Message::embed(embed).with_components(vec![Component::buttons(vec![button])]);
    call.answer_privately(&message).await
}
