//! A proof of identity asked from the file of a member: silenced until they give it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Acting, JOURNAL, refused};
use base_discord::requests::messages::tell;
use base_web::response::Failure;
use entities_protection::security_verification::VerificationLevel;
use guild_core::{journal, language};
use guild_moderation::{
    asked_verifications::{
        Wording, ask as open,
        asked_too_often::{self, Asking},
        link_of,
        threshold::silence,
    },
    bot_texts::said,
};

pub(super) async fn ask(acting: &Acting<'_>) -> Result<Value, Failure> {
    let (db, member) = (&acting.engine.db, acting.member);
    let guild_id = member.guild_id.as_str();
    let target = acting.present("api.member_action_absent")?;
    if !acting.reach().await?.may_time_out(target) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.member_action_timeout_refused",
        ));
    }
    let server = (*acting.checked.server).as_ref();
    let server_name = server.map_or(guild_id, |server| server.name.as_str());
    let lang = language::spoken_on(db, guild_id).await;
    let asking = Asking {
        guild_id,
        server_name,
        moderator: &acting.moderator,
        user_id: target.id(),
        lang,
    };
    asked_too_often::check(db, asking).await?;

    let level = VerificationLevel::High;
    let asked = open(db, guild_id, target.id(), level, None).await?;
    let why = format!(
        "Vérification de sécurité requise par {}",
        acting.moderator.tag
    );
    let is_silenced = silence(guild_id, target, &why)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(?error, guild_id, "membre à vérifier non exclu");
            false
        });

    let is_written = match Wording::of(db, guild_id).await? {
        Some(wording) => {
            let message = wording.message(server_name, &link_of(&asked), None, lang);
            let sent_from = said(lang, "y3_patch_sent_from", &[("server", server_name)]);
            let sent = tell(target.id(), message, &sent_from).await;
            sent.inspect_err(|refusal| {
                tracing::warn!(%refusal, guild_id, "demande de vérification non reçue");
            })
            .is_ok()
        }
        None => false,
    };
    let yes = |is: bool| if is { "Oui" } else { "Non" };
    let details = format!(
        "Vérification forcée pour {}. Raison: {}. DM envoyé: {}. Membre mis en Timeout: {}.",
        acting.named_target(),
        acting.reason,
        yes(is_written),
        yes(is_silenced),
    );
    let action = "Demande de vérification forcée";
    journal::note_by_hand(db, member, JOURNAL, action, &details).await;
    Ok(json!({ "ok": true, "dmSent": is_written }))
}
