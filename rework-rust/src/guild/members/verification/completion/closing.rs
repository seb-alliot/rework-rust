//! The answer written for good, with the link it leads to.
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{Proof, duplicates::Duplicate};
use crate::double_accounts::{
    pairing::{Linking, write_link},
    suspected_links::propose,
};
use base_database::db::{now, set_if_present};
use entities_protection::security_verification::{
    ActiveModel, Column, Entity, Model, VerificationStatus,
};
use entities_sanctions::linked_account::LinkedAccountType;

/// What the database keeps of the answer.
pub(super) struct Closing<'a> {
    pub asked: &'a Model,
    pub proof: &'a Proof,
    pub duplicate: Option<&'a Duplicate>,
    pub is_linked: bool,
    pub data_id: &'a str,
    pub lang: Lang,
}

impl Closing<'_> {
    /// `false` when the link was answered or replaced meanwhile: it is used once.
    pub async fn write(&self, db: &ADb) -> Result<bool, DbErr> {
        let (proof, duplicate) = (self.proof, self.duplicate);
        let status = if duplicate.is_some() {
            VerificationStatus::Flagged
        } else {
            VerificationStatus::Verified
        };
        let answered = ActiveModel {
            status: Set(status),
            verified_discord_id: Set(Some(proof.discord_id.clone())),
            verified_at: Set(Some(now())),
            ip_address: Set(proof.ip.clone()),
            device_info: set_if_present(proof.device.clone().map(Some)),
            email: set_if_present(proof.email.clone().map(Some)),
            connections: set_if_present(proof.connections.clone().map(Some)),
            guilds: set_if_present(proof.servers.clone().map(Some)),
            user_fetched: set_if_present(proof.account.clone().map(Some)),
            duplicate_detected: Set(duplicate.is_some()),
            duplicate_user_id: Set(duplicate.map(|duplicate| duplicate.other_id.clone())),
            duplicate_evidence: Set(duplicate.map(|duplicate| duplicate.evidence.clone())),
            ..Default::default()
        };
        let transaction = db.begin().await?;
        let written = Entity::update_many()
            .set(answered)
            .filter(Column::Id.eq(self.asked.id.as_str()))
            .filter(Column::Status.eq(VerificationStatus::Pending))
            .exec(&transaction)
            .await?;
        if written.rows_affected == 0 {
            return Ok(false);
        }
        if let Some(duplicate) = duplicate {
            let evidence = duplicate.evidence.clone();
            if self.is_linked {
                let linking = Linking {
                    pair: &duplicate.pair,
                    kind: LinkedAccountType::Automatic,
                    reason: &duplicate.linked_because(self.lang),
                    metadata: Some(evidence),
                };
                write_link(&transaction, None, self.data_id, linking).await?;
            } else {
                let reason = duplicate.proposed_because();
                propose(
                    &transaction,
                    self.data_id,
                    &duplicate.pair,
                    reason,
                    evidence,
                )
                .await?;
            }
        }
        transaction.commit().await?;
        Ok(true)
    }
}
