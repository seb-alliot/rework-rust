//! Another account behind the one that answers: a sign-in with it, or an earlier
//! verification from the same address or the same device.
use runique::sea_orm::sea_query::SimpleExpr;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
    utils::aliases::ADb,
};

use super::Proof;
use crate::double_accounts::pairing::Pair;
use base_database::db::now;
use base_writing::format::iso_date;
use entities_protection::security_verification::{Column, Entity, Model, VerificationStatus};
use guild_moderation::bot_texts::said;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    /// Signed in with an account that isn't the one asked.
    OtherAccount,
    SameAddress,
    SameDevice,
}

pub(super) struct Duplicate {
    /// The account asked, and `other_id`.
    pub pair: Pair,
    pub user_id: String,
    pub other_id: String,
    pub method: Method,
    /// The same account by its address and by its device; one of them alone may be a
    /// family or a shared computer.
    pub is_strong: bool,
    pub evidence: Value,
}

impl Duplicate {
    /// Never for another account signed in: the link may have been passed on to somebody
    /// else, to trick them. The staff decides.
    pub fn may_be_linked(&self) -> bool {
        self.method != Method::OtherAccount
    }

    /// Why the staff is asked, kept with the pending link.
    pub fn proposed_because(&self) -> &'static str {
        match self.method {
            Method::OtherAccount => {
                "Vérification de sécurité : connexion avec un autre compte Discord que celui \
                 attendu."
            }
            Method::SameAddress => "Vérification de sécurité : même IP, à confirmer.",
            Method::SameDevice => {
                "Vérification de sécurité : même appareil/navigateur, à confirmer."
            }
        }
    }

    pub fn linked_because(&self, lang: Lang) -> String {
        let method = match self.method {
            Method::SameAddress => "x8_secverif_method_ip",
            Method::SameDevice | Method::OtherAccount => "x8_secverif_method_device",
        };
        let method = said(lang, method, &[]);
        said(lang, "x8_secverif_autolink_reason", &[("method", &method)])
    }
}

pub(super) async fn find(
    db: &ADb,
    asked: &Model,
    proof: &Proof,
) -> Result<Option<Duplicate>, DbErr> {
    let user_id = asked.user_id.as_str();
    let detected_at = iso_date(&now());
    if let Some(pair) = Pair::of(user_id, &proof.discord_id) {
        let evidence = json!({
            "expectedUserId": user_id,
            "authenticatedUserId": proof.discord_id,
            "ipAddress": proof.ip,
            "deviceInfo": proof.device,
            "detectedAt": detected_at,
            "method": "oauth_mismatch",
        });
        return Ok(Some(Duplicate {
            pair,
            user_id: user_id.to_string(),
            other_id: proof.discord_id.clone(),
            method: Method::OtherAccount,
            is_strong: false,
            evidence,
        }));
    }

    let by_address = async {
        match &proof.ip {
            Some(ip) => answered(db, asked, Column::IpAddress.eq(ip.as_str())).await,
            None => Ok(Vec::new()),
        }
    };
    let by_device = async {
        match &proof.device {
            Some(device) => answered(db, asked, Column::DeviceInfo.eq(device.clone())).await,
            None => Ok(Vec::new()),
        }
    };
    let (by_address, by_device) = tokio::try_join!(by_address, by_device)?;

    // The account found both ways comes before the others of the same address.
    let both = by_address.iter().find(|id| by_device.contains(id));
    let is_strong = both.is_some();
    let (method, other_id) = match (both.or(by_address.first()), by_device.first()) {
        (Some(id), _) => (Method::SameAddress, id.clone()),
        (None, Some(id)) => (Method::SameDevice, id.clone()),
        (None, None) => return Ok(None),
    };
    let evidence = if method == Method::SameAddress {
        json!({
            "sharedIp": proof.ip,
            "matchedUserIds": by_address,
            "detectedAt": detected_at,
            "method": "ip_match",
        })
    } else {
        json!({
            "sharedDevice": proof.device,
            "matchedUserIds": by_device,
            "detectedAt": detected_at,
            "method": "device_match",
        })
    };
    Ok(Pair::of(user_id, &other_id).map(|pair| Duplicate {
        pair,
        user_id: user_id.to_string(),
        other_id,
        method,
        is_strong,
        evidence,
    }))
}

/// The other accounts of the server verified with the same thing, the latest first.
async fn answered(db: &ADb, asked: &Model, same: SimpleExpr) -> Result<Vec<String>, DbErr> {
    const READ: u64 = 5;

    let all: Vec<String> = search!(Entity =>
        GuildId eq asked.guild_id.as_str(),
        UserId ne asked.user_id.as_str(),
        Status in ([VerificationStatus::Verified, VerificationStatus::Flagged]),
        desc VerifiedAt,
    )
    .into_select()
    .filter(same)
    .select_only()
    .column(Column::UserId)
    .limit(READ)
    .into_tuple()
    .all(db)
    .await?;
    let mut others: Vec<String> = Vec::new();
    for id in all {
        if !others.contains(&id) {
            others.push(id);
        }
    }
    Ok(others)
}
