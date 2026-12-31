//! Getting the link of a verification to the member: in private, else in a thread or a
//! ticket opened for them, with the staff told that they are closed to private messages.
// Bot: verificationDeliveryService.ts.
mod fallback;
mod staff;

use runique::{prelude::*, translation::Lang};

use crate::{applied_sanctions::Person, bot_texts::said};
use base_discord::{
    requests::messages::{Message, tell},
    server_content::server::{Member, Server},
};
use entities_protection::security_verification::{ActiveModel, Model};

pub use entities_protection::security_verification::VerificationFallbackKind as FallbackKind;
pub use fallback::close;
pub use staff::{managers_of, tell_completed};

/// A link to bring to a member.
pub struct Parcel<'a> {
    pub server: &'a Server,
    pub user: &'a Person,
    /// `None` when they aren't on the server: nothing can be opened for them there.
    pub member: Option<&'a Member>,
    pub asked: &'a Model,
    /// Why they are asked, for the staff and for the thread.
    pub reason: &'a str,
    pub lang: Lang,
}

/// Where the link ended up.
pub struct Delivered {
    pub in_private: bool,
    pub fallback: Option<Fallback>,
}

impl Delivered {
    /// As the journal of the dashboard says it.
    pub fn noted(&self) -> String {
        match &self.fallback {
            _ if self.in_private => "Oui.".to_string(),
            Some(fallback) => {
                let kind = match fallback.kind {
                    FallbackKind::Thread => "thread privé",
                    FallbackKind::Ticket => "ticket",
                };
                let id = &fallback.channel_id;
                format!("Non (MP fermés). Repli: {kind} <#{id}>.")
            }
            None => "Non (MP fermés). Repli: aucun (échec de création).".to_string(),
        }
    }
}

pub struct Fallback {
    pub kind: FallbackKind,
    pub channel_id: String,
}

/// Brings the link, `message` written as many times as it is tried. Never fails: what
/// couldn't be done is in the answer, and said to the staff.
pub async fn deliver(
    db: &ADb,
    parcel: &Parcel<'_>,
    message: impl Fn() -> Message + Send,
) -> Delivered {
    let sent_from = said(
        parcel.lang,
        "y3_patch_sent_from",
        &[("server", &parcel.server.name)],
    );
    let first = message();
    match tell(&parcel.user.id, first, &sent_from).await {
        Ok(_) => {
            return Delivered {
                in_private: true,
                fallback: None,
            };
        }
        Err(refusal) => {
            let user_id = &parcel.user.id;
            tracing::info!(%refusal, user_id, "lien de vérification non reçu en privé");
        }
    }

    let opened = match parcel.member {
        Some(member) => {
            let message = message();
            fallback::open(db, parcel, member, message)
                .await
                .ok_or("x8_verifdelivery_no_fallback")
        }
        None => Err("x8_verifdelivery_not_member"),
    };
    if let Ok(fallback) = &opened {
        keep(db, parcel, fallback).await;
    }
    staff::tell_undelivered(db, parcel, opened.as_ref().map_err(|why| *why)).await;
    Delivered {
        in_private: false,
        fallback: opened.ok(),
    }
}

/// Keeps where the link is, to close it once the member proved who they are.
async fn keep(db: &ADb, parcel: &Parcel<'_>, fallback: &Fallback) {
    let kept = ActiveModel {
        id: Set(parcel.asked.id.clone()),
        fallback_channel_id: Set(Some(fallback.channel_id.clone())),
        fallback_kind: Set(Some(fallback.kind.clone())),
        ..Default::default()
    };
    if let Err(error) = kept.update(db).await {
        tracing::warn!(%error, "salon de repli d'une vérification non enregistré");
    }
}
