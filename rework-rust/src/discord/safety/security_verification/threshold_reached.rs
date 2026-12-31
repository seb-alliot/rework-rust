//! The button of the alert that says a member has too many warnings: asks them at once.
// Bot: interactionHandler.ts, `verif_threshold_trigger`.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::{Message, tell},
    server_content::server,
};
use base_web::response::Failure;
use base_writing::sent_values::FilledText;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_servers::guild::{self, VerificationLevel};
use guild_core::journal::{self, Entry};
use guild_moderation::asked_verifications::{Wording, ask, level_of, link_of, threshold::silence};

/// The account of the member follows.
pub const ASK: &str = "verif_threshold_trigger:";

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Setting {
    verification_level_command: VerificationLevel,
    verification_warn_reason: String,
}

pub async fn ask_now(call: &ComponentCall) -> Result<(), Failed> {
    let user_id = call.custom_id.strip_prefix(ASK).unwrap_or_default();
    let Some(guild_id) = call.guild_id.as_deref().filter(|_| !user_id.is_empty()) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        let why = said(call.lang, "x2_ih_verif_no_permission");
        return call.answer_privately(&Message::text(why)).await;
    }
    call.answer_later_privately().await?;
    let told = bring(call, guild_id, user_id)
        .await
        .unwrap_or_else(|failure| {
            tracing::error!(?failure, guild_id, user_id, "vérification non lancée");
            said(call.lang, "x2_ih_generic_error")
        });
    call.edit_answer(&Message::text(told)).await
}

async fn bring(call: &ComponentCall, guild_id: &str, user_id: &str) -> Result<String, Failure> {
    let (db, lang) = (&call.engine.db, call.lang);
    let Some(user) = server::ask_user(user_id).await? else {
        return Ok(said(lang, "x2_ih_verif_user_missing"));
    };
    let server = server::server(guild_id).await?;
    let setting = Setting::of_server(db, guild_id).await?;
    let wording = Wording::of_server(db, guild_id).await?;
    let (Some(server), Some(setting), Some(wording)) = ((*server).as_ref(), setting, wording)
    else {
        return Err(DbErr::RecordNotFound(guild_id.to_string()).into());
    };
    let level = level_of(&setting.verification_level_command);
    let asked = ask(db, guild_id, user_id, level, None).await?;

    let moderator = call.user_tag();
    let why = said_with(lang, "x2_ih_verif_timeout_reason", &[("tag", &moderator)]);
    let is_silenced = match server::ask_member(guild_id, user_id).await? {
        Some(member) => silence(guild_id, &member, &why).await,
        None => false,
    };
    let own = Some(setting.verification_warn_reason.as_str()).filled();
    let usual = || said(lang, "x2_ih_verif_default_reason");
    let reason = own.map_or_else(usual, str::to_string);
    let reason = Some((said(lang, "x2_ih_verif_reason_field"), reason));
    let message = wording.message(&server.name, &link_of(&asked), reason, lang);
    let sent_from = said_with(lang, "y3_patch_sent_from", &[("server", &server.name)]);
    let sent = tell(user_id, message, &sent_from).await;
    let is_written = sent
        .inspect_err(|refusal| {
            tracing::info!(%refusal, user_id, "lien de vérification non reçu en privé");
        })
        .is_ok();

    let yes = |is: bool| if is { "Oui" } else { "Non" };
    let details = format!(
        "Lancée depuis le bouton de notification staff. Timeout: {}. DM: {}.",
        yes(is_silenced),
        yes(is_written),
    );
    let entry = Entry {
        module: "Vérification",
        action: "Vérification forcée via seuil warns (staff)",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    let who = format!("{moderator} ({})", call.user_id);
    let context = format!("{} ({user_id})", user.tag());
    // The member is asked already: a journal that can't be written changes nothing.
    if let Err(error) = journal::write(db, guild_id, who, entry, context).await {
        tracing::warn!(%error, guild_id, "vérification lancée non journalisée");
    }
    call.take_buttons_away(|_| ()).await;

    let mut told = vec![said_with(
        lang,
        "x2_ih_verif_started",
        &[("userId", user_id)],
    )];
    if !is_silenced {
        told.push(said(lang, "x2_ih_verif_no_timeout"));
    }
    if !is_written {
        told.push(said(lang, "x2_ih_verif_no_dm"));
    }
    Ok(told.join("\n"))
}
