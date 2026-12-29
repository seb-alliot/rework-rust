//! The invitations the bot makes itself, noted with what they are for: the arrivals they
//! bring are counted under it.
// Bot: inviteService.ts, `recordBotInvite`.
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use base_database::db::now;
use base_discord::server_content::invitations::Invitation;
use base_writing::sent_values::{cut_text, date_in, length};
use entities_measures::guild_invite::{ActiveModel, Column, Entity};

const LONGEST_SOURCE: usize = 60;

/// `Appel-Ban` out of `Appel` and `Ban`: what those of one feature are grouped by.
pub fn source_of(feature: &str, detail: &str) -> String {
    let detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
    let source = if detail.is_empty() {
        feature.to_string()
    } else {
        format!("{feature}-{detail}")
    };
    if length(&source) > LONGEST_SOURCE {
        format!("{}…", cut_text(&source, LONGEST_SOURCE - 1))
    } else {
        source
    }
}

/// Notes what `invitation` is for. The invitation works without it: failing to is only
/// logged.
pub async fn note(db: &ADb, guild_id: &str, invitation: &Invitation, source: String) {
    let whole = |number: Option<u32>| number.and_then(|number| i32::try_from(number).ok());
    let inviter = invitation.inviter.as_ref();
    let noted = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        code: Set(invitation.code.clone()),
        inviter_id: Set(inviter.map(|inviter| inviter.id.clone())),
        inviter_tag: Set(inviter.map(|inviter| inviter.tag())),
        source_label: Set(Some(source)),
        uses: Set(whole(invitation.uses).unwrap_or(0)),
        max_uses: Set(whole(invitation.max_uses)),
        expires_at: Set(invitation.expires_at.as_deref().and_then(date_in)),
        is_temporary: Set(invitation.temporary),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    // The bot, told of it by Discord, may have written it first.
    let noted = Entity::insert(noted)
        .on_conflict(
            OnConflict::column(Column::Code)
                .update_columns([Column::SourceLabel, Column::UpdatedAt])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await;
    if let Err(error) = noted {
        tracing::warn!(%error, guild_id, "provenance d'une invitation non notée");
    }
}
