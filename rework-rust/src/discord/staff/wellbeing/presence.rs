//! Whether the people the cell keeps notes on are still on the server: once gone, their
//! notes live three months at the most. Followed as they leave and come back, and checked
//! every hour for what was missed.
// Bot: wellbeingProfiles.ts, events/wellbeingWatch.ts.
use base_database::db::now;
use base_discord::server_content::server;
use base_security::secret_box;
use discord_shared::{checks::failures::Failed, module::Heard, server::servers::is_still_served};
use entities_support::{wellbeing_profile as profile, wellbeing_profile_note as note};
use guild_wellbeing::sealed;
use runique::{chrono::Months, prelude::*, sea_orm::DerivePartialModel};
use twilight_model::gateway::event::Event;

const MONTHS_AFTER_LEAVING: Months = Months::new(3);

pub async fn on_move(heard: &Heard) -> Result<(), Failed> {
    let db = &heard.engine.db;
    match &heard.event {
        Event::MemberRemove(left) => {
            let (guild_id, user_id) = (left.guild_id.to_string(), left.user.id.to_string());
            let followed = search!(profile::Entity =>
                GuildId eq guild_id, SubjectUserId eq user_id)
            .first(db)
            .await?;
            if let Some(followed) = followed {
                mark_left(db, &followed.id).await?;
            }
        }
        Event::MemberAdd(came) => {
            let user_id = came.member.user.id.to_string();
            mark_back(db, &came.guild_id.to_string(), &user_id).await?;
        }
        _ => {}
    }
    Ok(())
}

async fn mark_left(db: &ADb, profile_id: &str) -> Result<(), DbErr> {
    let now = now();
    change(db, profile_id, profile::Column::SubjectLeftAt, Some(now)).await?;
    let last_day = now.checked_add_months(MONTHS_AFTER_LEAVING).unwrap_or(now);
    let shortened = note::ActiveModel {
        expires_at: Set(last_day),
        ..Default::default()
    };
    note::Entity::update_many()
        .set(shortened)
        .filter(note::Column::ProfileId.eq(profile_id))
        .filter(note::Column::ExpiresAt.gt(last_day))
        .exec(db)
        .await?;
    Ok(())
}

/// The new notes live as long as the cell says again; the others stay shortened.
async fn mark_back(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), DbErr> {
    let back = profile::ActiveModel {
        subject_left_at: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    profile::Entity::update_many()
        .set(back)
        .filter(profile::Column::GuildId.eq(guild_id))
        .filter(profile::Column::SubjectUserId.eq(user_id))
        .filter(profile::Column::SubjectLeftAt.is_not_null())
        .exec(db)
        .await?;
    Ok(())
}

async fn change(
    db: &ADb,
    profile_id: &str,
    column: profile::Column,
    value: impl Into<Value>,
) -> Result<(), DbErr> {
    profile::Entity::update_many()
        .col_expr(column, Expr::value(value))
        .col_expr(profile::Column::UpdatedAt, Expr::value(now()))
        .filter(profile::Column::Id.eq(profile_id))
        .exec(db)
        .await?;
    Ok(())
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "profile::Entity")]
struct Followed {
    id: String,
    guild_id: String,
    subject_user_id: String,
    subject_name: String,
    subject_left_at: Option<NaiveDateTime>,
}

/// Looks for every person followed, and copies the name they show now. Without an answer
/// from Discord nothing changes: it doesn't mean they left.
pub async fn check_everyone(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let everyone = profile::Entity::find()
        .order_by_asc(profile::Column::GuildId)
        .into_partial_model::<Followed>()
        .all(db)
        .await?;
    for of_server in everyone.chunk_by(|a, b| a.guild_id == b.guild_id) {
        let guild_id = of_server[0].guild_id.as_str();
        if !is_still_served(guild_id).await {
            continue;
        }
        if let Err(failure) = check(db, guild_id, of_server).await {
            tracing::warn!(%failure, guild_id, "présence des personnes suivies non vérifiée");
        }
    }
    Ok(())
}

async fn check(db: &ADb, guild_id: &str, people: &[Followed]) -> Result<(), Failed> {
    for person in people {
        let member = server::member(guild_id, &person.subject_user_id).await?;
        let Some(member) = &*member else {
            if person.subject_left_at.is_none() {
                mark_left(db, &person.id).await?;
            }
            continue;
        };
        if person.subject_left_at.is_some() {
            mark_back(db, guild_id, &person.subject_user_id).await?;
        }
        let known = secret_box::open_wellbeing(&person.subject_name, guild_id);
        let name = member.shown_name().trim();
        if !name.is_empty() && known.as_deref() != Some(name) {
            let name = sealed(name, guild_id)?;
            change(db, &person.id, profile::Column::SubjectName, name).await?;
        }
    }
    Ok(())
}
