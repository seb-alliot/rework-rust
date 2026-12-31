//! `/privacy`: what Kotbo keeps of a member, and how to stop it. Nothing is erased from here:
//! an account borrowed for five minutes would be enough
//! (`apps/bot/src/commands/utility/privacy.ts`).
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::emojis::Emojis,
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};

const SITE: &str = "https://kotbo.fr";
const PRIVACY_POLICY: &str = "https://kotbo.fr/privacy";
const COOKIES_POLICY: &str = "https://kotbo.fr/cookies";
const PRIVACY_EMAIL: &str = "privacy@kotbo.fr";
const CONTACT_EMAIL: &str = "contact@kotbo.fr";

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let field = |name: &str, values: &[(&str, &str)]| {
        let title = said(call.lang, &format!("privacy_field_{name}_title"));
        let value = said_with(call.lang, &format!("privacy_field_{name}_value"), values);
        (title, value, false)
    };
    // Their identifier goes in the letter they write: without it, no account is found.
    let writing = [("privacyEmail", PRIVACY_EMAIL), ("userId", &call.user_id)];
    let links = [
        ("siteUrl", SITE),
        ("policyUrl", PRIVACY_POLICY),
        ("cookiesUrl", COOKIES_POLICY),
        ("contactEmail", CONTACT_EMAIL),
    ];
    let lock = Emojis::of_discord().await.draw(":lock:");
    let embed = Embed {
        title: format!("{lock} {}", said(call.lang, "privacy_title")),
        description: Some(said(call.lang, "privacy_intro")),
        color: PRIMARY,
        fields: vec![
            field("data", &[]),
            field("rights", &[]),
            field("erase", &writing),
            field("kept", &[]),
            field("links", &links),
        ],
        footer: Some(said(call.lang, "x11_embeds_footer_assistant")),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    call.answer_privately(&Message::embed(embed)).await
}
