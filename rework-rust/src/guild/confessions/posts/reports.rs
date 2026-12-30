//! A member who reports a confession or a reply to the staff.
use runique::prelude::*;
use runique::sea_orm::TryInsertResult;

use super::{
    Place,
    channels::private_log,
    message_url,
    shown::{Entry, Report, State, journal},
    targets::{Target, find},
};
use crate::settings::Settings;
use base_database::{
    data_server::data_server,
    db::{now, short_id},
};
use entities_community_life::confession_report::{ActiveModel, Column, Entity};

pub enum Reported {
    Done,
    Already,
    NotFound,
    /// The staff has no private log.
    Unavailable,
}

/// Writes the report in the private log, once by member and by message.
pub async fn report(
    place: Place<'_>,
    target: &Target,
    reporter_id: &str,
    reason: &str,
) -> Result<Reported, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let Some(found) = find(db, guild_id, target).await? else {
        return Ok(Reported::NotFound);
    };
    let Some(message_id) = found.message_id().filter(|_| !found.is_removed()) else {
        return Ok(Reported::NotFound);
    };
    let settings = Settings::read_or_usual(db, guild_id).await?;
    if private_log(guild_id, &settings).await.is_none() {
        return Ok(Reported::Unavailable);
    }

    let added = Entity::insert_many([ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_server(db, guild_id).await),
        confession_id: Set(found.confession.id.clone()),
        reply_id: Set(found.reply_id()),
        target_id: Set(found.id().to_string()),
        reporter_id: Set(reporter_id.to_string()),
        reason: Set(reason.to_string()),
        created_at: Set(now()),
    }])
    .on_conflict_do_nothing_on([Column::TargetId, Column::ReporterId])
    .exec_without_returning(db)
    .await?;
    if !matches!(added, TryInsertResult::Inserted(count) if count > 0) {
        return Ok(Reported::Already);
    }

    let channel_id = found.channel_id(settings.channel_id.as_deref());
    let entry = Entry {
        target: target.clone(),
        state: State::Reported,
        title: found.label(place.lang),
        content: found.content(),
        url: channel_id.map(|channel_id| message_url(guild_id, channel_id, message_id)),
        // The staff has to ask for it, which is kept.
        author_id: None,
        is_sensitive: !found.is_reply() && found.confession.sensitive,
        report: Some(Report {
            reporter_id,
            reason,
        }),
    };
    if journal(place, &settings, entry).await {
        return Ok(Reported::Done);
    }
    // The staff knows nothing of it: the member may report it again.
    Entity::delete_many()
        .filter(Column::TargetId.eq(found.id()))
        .filter(Column::ReporterId.eq(reporter_id))
        .exec(db)
        .await?;
    Ok(Reported::Unavailable)
}
