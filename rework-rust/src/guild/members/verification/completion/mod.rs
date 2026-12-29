//! What a proof of identity changes: the verification is closed, another account of the
//! same member looked for, and the way in opened when there is none.
// Bot: securityVerificationService.ts, `completeVerification`.
mod closing;
mod duplicates;
mod staff_alert;
mod way_in;

use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, current_lang, t, with_lang},
    utils::aliases::ADb,
};

use self::closing::Closing;
use crate::double_accounts::{decisions::Server, pairing::tell_linked};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_protection::security_verification::Model;
use entities_sanctions::ban_appeal_config;
use entities_servers::guild::{self, VerificationAction};
use guild_core::{language, network::data_server};
use guild_moderation::{
    applied_sanctions::linked_accounts::settings_of,
    asked_verifications::delivery::{Fallback, close, tell_completed},
    bot_texts::said,
};

/// Who answered, and what the server's level of verification asks about them.
pub struct Proof {
    pub discord_id: String,
    /// `None` when it isn't known: it is then compared with nobody's.
    pub ip: Option<String>,
    pub device: Option<Value>,
    pub email: Option<String>,
    pub connections: Option<Value>,
    pub servers: Option<Value>,
    /// Their account, as Discord writes it.
    pub account: Option<Value>,
}

/// What the page of the verification is told.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Completed {
    pub success: bool,
    message: String,
    duplicate_detected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    duplicate_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    invite_url: Option<String>,
}

/// What the server chose for its verifications.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Rules {
    verification_action: VerificationAction,
    verification_log_channel_id: Option<String>,
    verification_role_id: Option<String>,
    verification_save_ip: bool,
    verification_save_device: bool,
}

/// What it chose for those that follow an appeal.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "ban_appeal_config::Entity")]
struct AppealRules {
    appeal_save_ip: bool,
    appeal_save_device: bool,
    invite_channel_id: Option<String>,
    accept_message: Option<String>,
}

/// Goes through to the end even when the page is closed meanwhile.
pub async fn complete(engine: &AEngine, asked: Model, proof: Proof) -> Result<Completed, Failure> {
    let work = settle(AEngine::clone(engine), asked, proof);
    let work = tokio::spawn(with_lang(current_lang(), work));
    work.await.unwrap_or_else(|error| {
        tracing::error!(%error, "vérification interrompue");
        let why = t("api.verify_broken");
        Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why))
    })
}

async fn settle(engine: AEngine, asked: Model, mut proof: Proof) -> Result<Completed, Failure> {
    let db = &engine.db;
    let guild_id = asked.guild_id.as_str();
    let lang = language::spoken_on(db, guild_id).await;
    let rules = guild::Entity::find_by_id(guild_id)
        .into_partial_model::<Rules>()
        .one(db)
        .await?;
    let appeal_rules = match &asked.appeal_id {
        Some(_) => {
            search!(ban_appeal_config::Entity => GuildId eq guild_id)
                .into_select()
                .into_partial_model::<AppealRules>()
                .one(db)
                .await?
        }
        None => None,
    };
    let (keeps_ip, keeps_device) = if asked.appeal_id.is_some() {
        appeal_rules.as_ref().map_or((true, true), |rules| {
            (rules.appeal_save_ip, rules.appeal_save_device)
        })
    } else {
        rules.as_ref().map_or((true, true), |rules| {
            (rules.verification_save_ip, rules.verification_save_device)
        })
    };
    proof.ip = proof.ip.filter(|_| keeps_ip);
    proof.device = proof.device.filter(|_| keeps_device);

    let data_id = data_server(db, guild_id).await;
    let duplicate = duplicates::find(db, &asked, &proof).await?;
    let is_linked = match &duplicate {
        Some(duplicate) if duplicate.may_be_linked() => {
            let always = rules
                .as_ref()
                .is_some_and(|rules| rules.verification_action == VerificationAction::AutoLink);
            always || duplicate.is_strong && settings_of(db, guild_id).await?.links_strong_signals
        }
        _ => false,
    };
    let closing = Closing {
        asked: &asked,
        proof: &proof,
        duplicate: duplicate.as_ref(),
        is_linked,
        data_id: &data_id,
        lang,
    };
    if !closing.write(db).await? {
        return Ok(Completed {
            success: false,
            message: said(lang, "x8_secverif_invalid_token", &[]),
            duplicate_detected: false,
            duplicate_user_id: None,
            invite_url: None,
        });
    }

    if let Some(duplicate) = &duplicate {
        if is_linked {
            let server = Server {
                own: guild_id,
                data: &data_id,
            };
            tell_linked(db, server, None, &duplicate.pair).await;
            forget_server_at_once(&engine, guild_id).await;
        }
        let channel = rules
            .as_ref()
            .and_then(|rules| rules.verification_log_channel_id.as_deref());
        staff_alert::tell(db, guild_id, duplicate, is_linked, channel).await;
        if !duplicate.may_be_linked() {
            return Ok(Completed {
                success: true,
                message: said(lang, "x8_secverif_mismatch", &[]),
                duplicate_detected: true,
                duplicate_user_id: Some(duplicate.other_id.clone()),
                invite_url: None,
            });
        }
    }

    let mut invite_url = None;
    if duplicate.is_none() {
        if let Some(appeal_id) = &asked.appeal_id {
            let rules = appeal_rules.as_ref();
            invite_url = way_in::lift_ban(db, &asked, appeal_id, rules).await?;
        }
        let role_id = rules
            .as_ref()
            .and_then(|rules| rules.verification_role_id.as_deref());
        if let Err(error) = way_in::open(db, &asked, &data_id, role_id, lang).await {
            let user_id = &asked.user_id;
            tracing::warn!(?error, user_id, "accès non rendu après la vérification");
        }
    }
    close_fallback(db, &asked, lang).await;
    if asked.appeal_id.is_none() && duplicate.is_none() {
        let passed = BusinessEvent::VerificationPassed {
            user_id: asked.user_id.clone(),
            method: "SECURITY",
        };
        announce(guild_id, &passed);
    }
    let origin = match asked.appeal_id {
        Some(_) => "x8_secverif_origin_appeal",
        None => "x8_secverif_origin_security",
    };
    let origin = said(lang, origin, &[]);
    tell_completed(db, guild_id, &asked.user_id, duplicate.is_some(), origin).await;

    let message = match (&duplicate, &asked.appeal_id) {
        (Some(_), _) => "x8_secverif_result_duplicate",
        (None, Some(_)) => "x8_secverif_result_unbanned",
        (None, None) => "x8_secverif_result_ok",
    };
    Ok(Completed {
        success: true,
        message: said(lang, message, &[]),
        duplicate_detected: duplicate.is_some(),
        duplicate_user_id: duplicate.map(|duplicate| duplicate.other_id),
        invite_url,
    })
}

/// The thread or the ticket the link was left in, for a member closed to private messages.
async fn close_fallback(db: &ADb, asked: &Model, lang: Lang) {
    let place = asked.fallback_channel_id.as_ref();
    let Some((channel_id, kind)) = place.zip(asked.fallback_kind.as_ref()) else {
        return;
    };
    let fallback = Fallback {
        kind: kind.clone(),
        channel_id: channel_id.clone(),
    };
    close(db, &asked.guild_id, &fallback, lang).await;
}
