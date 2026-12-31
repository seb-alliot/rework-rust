//! `/languages`: the language the bot speaks on the server, where it comes from, and the
//! panels written again in it (`apps/bot/src/commands/utility/language.ts`).
use runique::{prelude::*, translation::Lang};

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};
use guild_bot_language::{
    choose,
    panels::{self, Became, Outcome, redraw_voice_channels},
};
use guild_core::language::Spoken;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        let title = said(call.lang, "languages_guild_only_title");
        let why = said(call.lang, "languages_guild_only_desc");
        let embed = embeds::failure(call.lang, &title, why).await;
        return call.answer_privately(&Message::embed(embed)).await;
    };
    match call.path().as_slice() {
        ["lang"] => speak(call, guild_id, call.text("langue"), "languages_set").await,
        ["auto"] => speak(call, guild_id, None, "languages_auto").await,
        ["rerender"] => write_panels_again(call, guild_id).await,
        _ => show_current(call, guild_id).await,
    }
}

fn name_of(locale: &str, lang: Lang) -> String {
    said(lang, &format!("language_choice_{locale}"))
}

/// Changes the language, and says it in the new one.
async fn speak(
    call: &CommandCall,
    guild_id: &str,
    language: Option<&str>,
    text: &str,
) -> Result<(), Failed> {
    let changed = choose(&call.engine, guild_id, language).await?;
    let locale = changed.after.locale();
    // The others wait for `/languages rerender`.
    if locale != changed.before.locale() {
        redraw_voice_channels(&call.engine, guild_id);
    }
    let lang = Lang::from(locale);
    let title = said(lang, &format!("{text}_title"));
    let values = [("lang", &*name_of(locale, lang))];
    let body = said_with(lang, &format!("{text}_desc"), &values);
    let embed = embeds::success(lang, &title, body).await;
    call.answer(&Message::embed(embed)).await
}

async fn show_current(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let spoken = Spoken::on(&call.engine.db, guild_id).await?;
    let lang = Lang::from(spoken.locale());
    let step = |state: &str| said(lang, &format!("languages_step_{state}"));
    let is_chosen = spoken.chosen.is_some();
    let [first, second, third] = match (is_chosen, spoken.detected) {
        (true, _) => ["used", "skipped", "skipped"],
        (false, Some(_)) => ["unset", "used", "skipped"],
        (false, None) => ["unset", "unset", "used"],
    };
    let mode = format!("languages_current_mode_{}", spoken.mode());
    let values = [
        ("lang", &*name_of(spoken.locale(), lang)),
        ("mode", &said(lang, &mode)),
        ("step1", &step(first)),
        ("step2", &step(second)),
        ("step3", &step(third)),
    ];
    let title = said(lang, "languages_current_title");
    let body = said_with(lang, "languages_current_desc", &values);
    let embed = embeds::info(lang, &title, body).await;
    call.answer_privately(&Message::embed(embed)).await
}

async fn write_panels_again(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later().await?;
    let lang = call.lang;
    let report = panels::write_again(&call.engine, guild_id).await?;
    let details = if report.written() == 0 && report.failed() == 0 {
        said(lang, "languages_rerender_none")
    } else {
        let lines = report.0.iter().map(|outcome| line(lang, outcome));
        Vec::from_iter(lines).join("\n")
    };
    let values = [
        ("lang", &*name_of(lang.code(), lang)),
        ("details", &details),
    ];
    let title = said(lang, "languages_rerender_title");
    let body = said_with(lang, "languages_rerender_desc", &values);
    let embed = embeds::success(lang, &title, body).await;
    call.edit_answer(&Message::embed(embed)).await
}

fn line(lang: Lang, outcome: &Outcome) -> String {
    let panel = said(lang, &format!("languages_rerender_panel_{}", outcome.panel));
    let became = match &outcome.became {
        Became::Written(count) => {
            let count = [("count", &*count.to_string())];
            said_with(lang, "languages_rerender_status_updated", &count)
        }
        Became::Absent => said(lang, "languages_rerender_status_skipped"),
        Became::Failed(why) => {
            said_with(lang, "languages_rerender_status_failed", &[("error", why)])
        }
    };
    format!("**{panel}** - {became}")
}
