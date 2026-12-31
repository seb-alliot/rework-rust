//! What of the planning a reminder may be about: only the staff sees it.
use runique::prelude::*;

use base_database::db::now;
use base_discord::Refusal;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, Suggestion},
};
use entities_team::{
    staff_call as planned_call, staff_meeting as meeting,
    staff_task::{self as task, TaskStatus},
};
use guild_core::{access, network::data_server};

const MOST_OF_EACH: u64 = 8;
const LONGEST_TITLE: usize = 80;

/// Whether the member may open the dashboard of the server.
pub async fn is_open_to(call: &Call, guild_id: &str) -> Result<bool, Failed> {
    match access::resolve(&call.engine.db, guild_id, &call.user_id).await {
        Ok(access) => Ok(access.is_some()),
        Err(Failure::Db(error)) => Err(error.into()),
        Err(Failure::Discord(error)) => Err(Refusal::from(error).into()),
        Err(Failure::Refused(..)) => Ok(false),
    }
}

/// The meetings and the calls to come, then the tasks not done, whose title holds `typed`.
pub async fn matching(call: &Call, guild_id: &str, typed: &str) -> Result<Vec<Suggestion>, Failed> {
    type Titled = (String, String);

    if !is_open_to(call, guild_id).await? {
        return Ok(Vec::new());
    }
    let (db, now) = (&call.engine.db, now());
    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();
    let meetings = search!(
        meeting::Entity => GuildId eq data_id, ScheduledAt gte now, Title icontains typed
    )
    .limit(MOST_OF_EACH)
    .into_select()
    .select_only()
    .columns([meeting::Column::Id, meeting::Column::Title])
    .into_tuple::<Titled>();
    let calls = search!(
        planned_call::Entity => GuildId eq data_id, ScheduledAt gte now, Title icontains typed
    )
    .limit(MOST_OF_EACH)
    .into_select()
    .select_only()
    .columns([planned_call::Column::Id, planned_call::Column::Title])
    .into_tuple::<Titled>();
    let tasks = search!(
        task::Entity =>
        GuildId eq data_id,
        Status in [TaskStatus::Pending, TaskStatus::InProgress],
        Title icontains typed
    )
    .limit(MOST_OF_EACH)
    .into_select()
    .select_only()
    .columns([task::Column::Id, task::Column::Title])
    .into_tuple::<Titled>();
    let (meetings, calls, tasks) =
        tokio::try_join!(meetings.all(db), calls.all(db), tasks.all(db))?;

    let kinds = [
        ("📅", "c6_rappel_ac_meeting", "meeting", meetings),
        ("📞", "c6_rappel_ac_call", "call", calls),
        ("📋", "c6_rappel_ac_task", "task", tasks),
    ];
    let mut suggestions = Vec::new();
    for (emoji, label, kind, found) in kinds {
        let label = said(call.lang, label);
        suggestions.extend(found.into_iter().map(|(id, title)| Suggestion {
            name: format!("{emoji} [{label}] {}", cut_text(&title, LONGEST_TITLE)),
            value: format!("{kind}:{id}"),
        }));
    }
    Ok(suggestions)
}
