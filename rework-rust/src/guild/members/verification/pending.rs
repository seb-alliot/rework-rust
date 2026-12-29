//! The verification a link opens, while it waits for its answer.
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use entities_protection::security_verification::{ActiveModel, Entity, Model, VerificationStatus};

/// `None` once it was answered, or past its end: it is then marked so.
pub(super) async fn of_token(db: &ADb, token: &str) -> Result<Option<Model>, DbErr> {
    let found = search!(Entity => Token eq token).first(db).await?;
    // The ones answered stay as they are: the double accounts are looked for among them.
    let Some(found) = found.filter(|found| found.status == VerificationStatus::Pending) else {
        return Ok(None);
    };
    if found.expires_at < now() {
        let ended = ActiveModel {
            id: Set(found.id),
            status: Set(VerificationStatus::Expired),
            ..Default::default()
        };
        ended.update(db).await?;
        return Ok(None);
    }
    Ok(Some(found))
}
