//! `/sanction`: a sanction given or lifted by name, a table followed, a history shown.
// Bot: commands/moderation/sanction.ts.
pub mod completion;
pub mod from_menu;

use base_discord::requests::messages::{Embed, Message, components::Component};
use discord_shared::{
    checks::failures::Failed,
    screens::{embeds, member_case::case_button},
    sending::calls::{CommandCall, tag_of},
};
use entities_sanctions::sanction::SanctionType;
use guild_moderation::{
    applied_sanctions::Person, ban_appeals::contest_notice::tell_before_ban, bot_texts::said,
};
use runique::prelude::tracing;

use crate::{
    giving::{self, Asked, Done},
    history,
    stopped::Stopped,
};

const USUAL_GRAVITY: i32 = 1;

pub async fn sanction(call: &CommandCall) -> Result<(), Failed> {
    let path = call.path();
    let what = path.first().copied().unwrap_or_default();
    let is_public = what == "list" && call.boolean("public").unwrap_or(false);
    if is_public {
        call.answer_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call).await;
    };
    let Some(chosen) = call.member("membre") else {
        return Ok(());
    };
    let target = Person::new(chosen.user.id.to_string(), tag_of(chosen.user));
    let lang = call.lang;
    if what == "list" {
        let Err(failure) = history::show(call, guild_id, target, is_public).await else {
            return Ok(());
        };
        let stopped = Stopped::from(failure);
        let embed = stopped.shown(lang, "b1_error", "b1_unknown_error").await;
        return call.edit_answer(&Message::embed(embed)).await;
    }

    let user_id = target.id.clone();
    let done = give(call, guild_id, target, chosen.user.bot, what).await;
    match done {
        Ok(done) => {
            tell_done(call, &user_id, done.embed).await?;
            if done.is_recorded {
                ask_for_report(call).await;
            }
            Ok(())
        }
        Err(stopped) => {
            let (title, reason) = match what {
                "tableau" => (
                    "b1_progressive_error_title",
                    "b1_progressive_error_fallback",
                ),
                _ => ("b1_error", "b1_unknown_error"),
            };
            let embed = stopped.shown(lang, title, reason).await;
            call.edit_answer(&Message::embed(embed)).await
        }
    }
}

async fn refuse_outside_servers(call: &CommandCall) -> Result<(), Failed> {
    let title = said(call.lang, "b1_server_required_title", &[]);
    let why = said(call.lang, "b1_server_required_desc", &[]);
    let embed = embeds::failure(call.lang, &title, why).await;
    call.edit_answer(&Message::embed(embed)).await
}

async fn give(
    call: &CommandCall,
    guild_id: &str,
    target: Person,
    is_bot: bool,
    what: &str,
) -> Result<Done, Stopped> {
    let reason = call.text("raison").unwrap_or_default().trim();
    let removes_invitations = call.boolean("delete-invites").unwrap_or(false);
    let asked = Asked::of(call, guild_id, target, reason, removes_invitations).await?;
    check(&asked, is_bot, what).await?;
    let written = call.text("duree");
    match what {
        "warn" => {
            let weight = call.integer("gravite");
            let weight = weight.and_then(|weight| i32::try_from(weight).ok());
            giving::warn(&asked, weight.unwrap_or(USUAL_GRAVITY)).await
        }
        "to" => giving::time_out(&asked, written.unwrap_or_default()).await,
        "jail" => giving::jail(&asked, written).await,
        "unjail" => giving::release(&asked).await,
        "kick" => kick(&asked).await,
        "ban" => ban(&asked).await,
        "tempban" => ban_for_a_while(&asked, written.unwrap_or_default()).await,
        "softban" => {
            asked.must_be_bannable("b1_cannot_softban_member").await?;
            asked.tell_before(SanctionType::Softban).await;
            giving::softban(&asked).await
        }
        "tableau" => {
            let table = call.text("nom").unwrap_or_default().trim();
            giving::progressive(asked, table, call.integer("bypass")).await
        }
        _ => Err(asked.refused("b1_unknown_subcommand_title", "b1_unknown_subcommand_desc")),
    }
}

/// Refuses a bot for what only means something to a person, oneself, the bot, and a member
/// as high as the moderator.
async fn check(asked: &Asked<'_>, is_bot: bool, what: &str) -> Result<(), Stopped> {
    const REFUSED: &str = "b1_action_refused";

    let why = if is_bot && what == "warn" {
        "b1_cannot_warn_bot"
    } else if asked.is_oneself() {
        "b1_cannot_sanction_self"
    } else if asked.is_the_bot().await? {
        "b1_cannot_sanction_bot"
    } else if asked.is_out_of_reach().await? {
        "b1_cannot_sanction_higher"
    } else if is_bot && what == "tableau" {
        "b1_cannot_sanction_a_bot"
    } else {
        return Ok(());
    };
    Err(asked.refused(REFUSED, why))
}

async fn kick(asked: &Asked<'_>) -> Result<Done, Stopped> {
    asked.must_be_kickable().await?;
    asked.tell_before(SanctionType::Kick).await;
    let mut embed = done(asked, "b1_kick_done_title", "b1_kick_done_desc").await;
    asked.add_reason(&mut embed);
    giving::kick(asked, &on_discord(asked), embed).await
}

async fn ban(asked: &Asked<'_>) -> Result<Done, Stopped> {
    asked.must_be_bannable("b1_cannot_ban_member").await?;
    let (db, guild_id) = (&asked.call.engine.db, asked.guild_id);
    if let Err(error) = tell_before_ban(db, guild_id, &asked.target.id).await {
        tracing::warn!(%error, guild_id, "lien de contestation non envoyé");
    }
    let mut embed = done(asked, "b1_ban_done_title", "b1_ban_done_desc").await;
    asked.add_reason(&mut embed);
    giving::ban(asked, None, &on_discord(asked), embed).await
}

async fn ban_for_a_while(asked: &Asked<'_>, written: &str) -> Result<Done, Stopped> {
    asked.must_be_bannable("b1_cannot_ban_member").await?;
    let lasts = asked.duration(written)?;
    asked.tell_before(SanctionType::TempBan).await;
    let mut embed = done(asked, "b1_tempban_done_title", "b1_tempban_done_desc").await;
    giving::add_duration(asked, &mut embed, lasts);
    asked.add_reason(&mut embed);
    giving::ban(asked, Some(lasts), &on_discord(asked), embed).await
}

async fn done(asked: &Asked<'_>, title: &str, description: &str) -> Embed {
    let about = [("user", asked.target.tag.as_str())];
    asked.success(title, description, &about).await
}

/// What the journal of Discord keeps.
fn on_discord(asked: &Asked<'_>) -> String {
    let about = [
        ("reason", asked.reason.as_str()),
        ("mod", asked.moderator.tag.as_str()),
    ];
    asked.said("x1_sanction_audit_reason", &about)
}

/// The sanction is given: refused with its button, what was done is told without it.
async fn tell_done(call: &CommandCall, user_id: &str, embed: Embed) -> Result<(), Failed> {
    let button = case_button(user_id, call.lang).await;
    let rows = vec![Component::buttons(vec![button])];
    let mut message = Message::embed(embed).with_components(rows);
    let Err(error) = call.edit_answer(&message).await else {
        return Ok(());
    };
    tracing::warn!(%error, "compte rendu de sanction refusé avec son bouton");
    message.components = None;
    call.edit_answer(&message).await
}

/// Reminds the moderator that a report waits for them. The sanction doesn't depend on it.
async fn ask_for_report(call: &CommandCall) {
    let title = said(call.lang, "b1_report_required_title", &[]);
    let why = said(call.lang, "b1_report_required_desc", &[]);
    let embed = embeds::info(call.lang, &title, why).await;
    if let Err(error) = call.follow_up_privately(&Message::embed(embed)).await {
        tracing::debug!(%error, "rappel du rapport non envoyé");
    }
}
