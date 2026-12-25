//! What the dashboard changes of an invite link in the database alone: where it
//! was shared, and whether it still counts. Discord isn't told of either.
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{database::db::now, web::response::Failure},
};
use entities_measures::guild_invite::{ActiveModel, Column, Entity};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
};

/// The section that opens the page: it has no module of its own.
const MEMBERS: &str = "members";

/// Refuses whoever may not change the links.
async fn check_changes(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let sections = Sections::of_any_module(db, member).await?;
    if sections.rights(MEMBERS).can_configure {
        return Ok(());
    }
    Err(sections::admins_only())
}

/// Names where the link was shared; `None` takes the name out.
pub async fn name_source(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    source: Option<String>,
) -> Result<(), Failure> {
    let details = match &source {
        Some(name) => {
            format!("L'invitation {code} est maintenant attribuée à la provenance « {name} ».")
        }
        None => format!("La provenance de l'invitation {code} a été retirée."),
    };
    let changed = ActiveModel {
        source_label: Set(source),
        ..Default::default()
    };
    let entry = journal::Entry {
        module: "Invitations",
        action: "Provenance invitation",
        details: &details,
        kind: "Settings",
        channel_id: None,
    };
    change(engine, member, code, changed, entry).await
}

/// Suspends the link, or restores it.
pub async fn suspend(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    is_suspended: bool,
) -> Result<(), Failure> {
    let (action, state) = if is_suspended {
        ("Suspension invitation", "suspendue")
    } else {
        ("Restauration invitation", "restaurée")
    };
    let details = format!("L'invitation {code} a été {state}.");
    let changed = ActiveModel {
        is_suspended: Set(is_suspended),
        ..Default::default()
    };
    let entry = journal::Entry {
        module: "Invitations",
        action,
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    change(engine, member, code, changed, entry).await
}

async fn change(
    engine: &AEngine,
    member: &InGuild,
    code: &str,
    mut changed: ActiveModel,
    entry: journal::Entry<'_>,
) -> Result<(), Failure> {
    let db = &engine.db;
    check_changes(db, member).await?;
    changed.updated_at = Set(now());
    let written = Entity::update_many()
        .set(changed)
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::Code.eq(code))
        .exec(db)
        .await?;
    if written.rows_affected == 0 {
        let why = t("api.invitation_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}
