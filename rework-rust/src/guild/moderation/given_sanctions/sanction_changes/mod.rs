//! What the sanctions page does to the sanctions already given: archived, no
//! longer contestable, or deleted. One deleted stays in the bin a while
//! (`deleted_sanctions`), from which it comes back with its reports and its
//! evidence. Nothing is undone on Discord.
mod archive_and_removal;
mod bin;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use archive_and_removal::{delete, note};
use base::{cache::shared_with_bot::forget_server_at_once, common::web::response::Failure};
use entities_sanctions::sanction;
use guild_core::{
    access::InGuild,
    features::sections::{Sections, admins_only},
    network::data_server,
};

pub use archive_and_removal::change_many;
pub use bin::restore;

const SANCTIONS: &str = "sanctions";

/// What is done to the sanctions picked.
#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    Archive,
    Unarchive,
    /// The member can't contest them anymore.
    Lock,
    Unlock,
    Delete,
}

impl Change {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "archive" => Self::Archive,
            "unarchive" => Self::Unarchive,
            "lock" => Self::Lock,
            "unlock" => Self::Unlock,
            "delete" => Self::Delete,
            _ => return None,
        })
    }

    /// As the journal files it.
    fn action(self) -> &'static str {
        match self {
            Self::Archive => "Archivage infractions",
            Self::Unarchive => "Désarchivage infractions",
            Self::Lock => "Verrouillage contestation",
            Self::Unlock => "Déverrouillage contestation",
            Self::Delete => "Suppression infractions",
        }
    }
}

/// Refuses those who may not do it: deleting is for the administrators, the rest
/// for who sets the section up and moderates.
pub async fn check_change(db: &ADb, member: &InGuild, change: Change) -> Result<(), Failure> {
    if change == Change::Delete {
        return check_removal(db, member).await;
    }
    check_moderation(db, member).await
}

/// Refuses those who may not add sanctions to the server, or change them.
pub async fn check_moderation(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, SANCTIONS).await?.rights(SANCTIONS);
    let access = member.access;
    if (access.can_manage_settings() || rights.can_configure) && access.can_moderate() {
        Ok(())
    } else {
        Err(admins_only())
    }
}

/// Refuses those who may neither delete a sanction nor bring one back.
pub async fn check_removal(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    Sections::of(db, member, SANCTIONS).await?;
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let why = t("api.sanctions_delete_admins_only");
    Err(Failure::refused(StatusCode::FORBIDDEN, &why))
}

/// Deletes the sanction `id`. Whoever calls it has gone through
/// [`check_removal`].
pub async fn delete_one(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let found = sanction::Entity::find()
        .filter(sanction::Column::Id.eq(id))
        .filter(sanction::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(sanction) = found else {
        let why = t("api.sanction_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    delete(db, member, &data_id, &[id]).await?;
    let target = sanction.target_tag.as_ref();
    let details = format!(
        "Infraction {id} supprimée ({}) pour {}.",
        sanction.kind.db_value(),
        target.unwrap_or(&sanction.target_user_id),
    );
    note(db, member, "Suppression infraction", &details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}
