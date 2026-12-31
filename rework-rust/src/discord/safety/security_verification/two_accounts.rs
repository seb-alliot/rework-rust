//! What the staff says of an account that looks like another: one member's, or two.
// Bot: securityVerificationService.ts, `handleVerificationStaffAction`.
use runique::prelude::*;

use base_database::db::read_column;
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_protection::security_verification::{ActiveModel, Column, Entity, VerificationStatus};
use entities_sanctions::linked_account::LinkedAccountType;
use entities_servers::guild;
use guild_members::{
    double_accounts::{Linking, Pair, link_by_hand},
    verification::give_verified_role,
};

/// The account verified, then the other, follow.
pub const SAME: &str = "secverif_validate:";
pub const DIFFERENT: &str = "secverif_reject:";

/// The server, the account verified and the other one, for who may decide.
async fn asked_of<'a>(
    call: &'a ComponentCall,
    prefix: &str,
) -> Result<Option<(&'a str, &'a str, &'a str)>, Failed> {
    let accounts = call.custom_id.strip_prefix(prefix);
    let accounts = accounts.and_then(|accounts| accounts.split_once(':'));
    let (Some(guild_id), Some((account, other))) = (call.guild_id.as_deref(), accounts) else {
        return Ok(None);
    };
    if !may_moderate(call, guild_id).await? {
        let why = said(call.lang, "x2_ih_no_permission");
        call.answer_privately(&Message::text(why)).await?;
        return Ok(None);
    }
    Ok(Some((guild_id, account, other)))
}

pub async fn link(call: &ComponentCall) -> Result<(), Failed> {
    let Some((guild_id, account, other)) = asked_of(call, SAME).await? else {
        return Ok(());
    };
    let Some(pair) = Pair::of(account, other) else {
        return Ok(());
    };
    call.update_later().await?;
    let reason = said(call.lang, "x8_secverif_validated_reason");
    let linking = Linking {
        pair: &pair,
        kind: LinkedAccountType::Automatic,
        reason: &reason,
        metadata: None,
    };
    link_by_hand(&call.engine, guild_id, &call.user_id, linking).await?;
    let about = [
        ("userId1", account),
        ("userId2", other),
        ("staffId", call.user_id.as_str()),
    ];
    call.settle(said_with(call.lang, "x8_secverif_linked_done", &about))
        .await
}

/// The proof the member gave stands, with the role it brings.
pub async fn dismiss(call: &ComponentCall) -> Result<(), Failed> {
    let Some((guild_id, account, other)) = asked_of(call, DIFFERENT).await? else {
        return Ok(());
    };
    call.update_later().await?;
    let db = &call.engine.db;
    let verified = ActiveModel {
        status: Set(VerificationStatus::Verified),
        duplicate_detected: Set(false),
        duplicate_user_id: Set(None),
        ..Default::default()
    };
    Entity::update_many()
        .set(verified)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(account))
        .filter(Column::DuplicateUserId.eq(other))
        .filter(Column::Status.eq(VerificationStatus::Flagged))
        .exec(&**db)
        .await?;

    let role_id = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::VerificationRoleId,
        (guild::Column::Id, guild_id),
    );
    let role_id = role_id.await?.flatten();
    if let Err(error) = give_verified_role(guild_id, account, role_id.as_deref()).await {
        tracing::warn!(?error, guild_id, account, "rôle des vérifiés non donné");
    }
    let about = [("staffId", call.user_id.as_str())];
    call.settle(said_with(call.lang, "x8_secverif_false_positive", &about))
        .await
}
