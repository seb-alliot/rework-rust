//! `/request-verification`, and « Request verification » in the menu of a member: silenced
//! until they prove who they are.
// Bot: request-verification.ts.
use runique::prelude::*;

use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::Message,
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{ChosenMember, CommandCall},
};
use entities_protection::security_verification::VerificationLevel;
use guild_core::{
    journal::{self, Entry},
    language,
};
use guild_moderation::{
    applied_sanctions::Person,
    asked_verifications::{
        Wording, ask,
        asked_too_often::{self, Asking},
        delivery::{Delivered, FallbackKind, Parcel, deliver},
        link_of,
        threshold::silence,
    },
};

pub async fn typed(call: &CommandCall) -> Result<(), Failed> {
    request(call, call.member("membre"), call.text("raison")).await
}

pub async fn from_menu(call: &CommandCall) -> Result<(), Failed> {
    request(call, call.target_member(), None).await
}

async fn request(
    call: &CommandCall,
    chosen: Option<ChosenMember<'_>>,
    reason: Option<&str>,
) -> Result<(), Failed> {
    let lang = call.lang;
    let Some(guild_id) = call.guild_id.as_deref() else {
        let why = said(lang, "x1_reqverif_guild_only");
        return call.answer_privately(&Message::text(why)).await;
    };
    call.answer_later_privately().await?;
    let user_id = chosen.map(|chosen| chosen.user.id.to_string());
    let member = match user_id {
        Some(user_id) => server::ask_member(guild_id, &user_id).await?,
        None => None,
    };
    let answer = match member {
        None => said(lang, "x1_reqverif_member_missing"),
        Some(member) if member.user.bot => said(lang, "x1_reqverif_is_bot"),
        Some(member) => {
            let usual = said(lang, "x1_reqverif_default_reason");
            let reason = reason.unwrap_or(&usual);
            let brought = bring(call, guild_id, &member, reason).await;
            brought.unwrap_or_else(|failure| refusal(call, failure))
        }
    };
    call.edit_answer(&Message::text(answer)).await
}

/// Why it isn't asked.
fn refusal(call: &CommandCall, failure: Failure) -> String {
    if let Failure::Refused(_, said) = &failure
        && let Some(why) = said["error"].as_str()
    {
        // About the member, and not the moderator who asks too much.
        let is_about_member = said.get("verifications").is_some();
        return if is_about_member {
            format!("❌ {why}")
        } else {
            why.to_string()
        };
    }
    tracing::error!(?failure, "vérification non demandée");
    said(call.lang, "x1_reqverif_error")
}

/// Asks for the proof; gives what who asked is told.
async fn bring(
    call: &CommandCall,
    guild_id: &str,
    member: &Member,
    reason: &str,
) -> Result<String, Failure> {
    let (db, lang) = (&call.engine.db, call.lang);
    let server = server::server(guild_id).await?;
    let wording = Wording::of_server(db, guild_id).await?;
    let (Some(server), Some(wording)) = ((*server).as_ref(), wording) else {
        return Err(DbErr::RecordNotFound(guild_id.to_string()).into());
    };
    let moderator = Person::new(call.user_id.as_str(), call.user_tag());
    let user_id = member.id();
    let asking = Asking {
        guild_id,
        server_name: &server.name,
        moderator: &moderator,
        user_id,
        lang,
    };
    asked_too_often::check(db, asking).await?;

    let asked = ask(db, guild_id, user_id, VerificationLevel::High, None).await?;
    let about = [("tag", moderator.tag.as_str())];
    let why = said_with(lang, "x1_reqverif_timeout_reason", &about);
    let is_silenced = silence(guild_id, member, &why).await;
    let link = link_of(&asked);
    let server_lang = language::spoken_on(db, guild_id).await;
    let parcel = Parcel {
        server,
        user: &Person::new(user_id, member.user.tag()),
        member: Some(member),
        asked: &asked,
        reason,
        lang: server_lang,
    };
    let delivered = deliver(db, &parcel, || {
        wording.message(&server.name, &link, None, server_lang)
    })
    .await;

    let details = format!(
        "Vérification forcée pour @{} ({user_id}). Raison: {reason}. DM envoyé: {} Timeout \
         appliqué: {}.",
        member.user.username,
        delivered.noted(),
        if is_silenced {
            "Oui"
        } else {
            "Non (Échec permissions)"
        },
    );
    let entry = Entry {
        module: "Sanctions",
        action: "Demande de vérification forcée",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    let who = format!("@{}", moderator.tag);
    // The link is already with the member: a journal that can't be written changes nothing.
    if let Err(error) = journal::write(db, guild_id, who, entry, server.name.clone()).await {
        tracing::warn!(%error, guild_id, "demande de vérification non journalisée");
    }
    Ok(told(call, user_id, is_silenced, &delivered))
}

fn told(call: &CommandCall, user_id: &str, is_silenced: bool, delivered: &Delivered) -> String {
    let lang = call.lang;
    let mut told = said_with(lang, "x1_reqverif_sent", &[("id", user_id)]);
    if !is_silenced {
        told += &said(lang, "x1_reqverif_timeout_warn");
    }
    match &delivered.fallback {
        _ if delivered.in_private => {}
        Some(fallback) => {
            let text = match fallback.kind {
                FallbackKind::Thread => "x1_reqverif_dm_closed_thread",
                FallbackKind::Ticket => "x1_reqverif_dm_closed_ticket",
            };
            told += &said_with(lang, text, &[("id", &fallback.channel_id)]);
        }
        None => told += &said(lang, "x1_reqverif_dm_failed"),
    }
    told
}
