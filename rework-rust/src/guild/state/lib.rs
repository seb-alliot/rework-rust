//! The state of a server: all the dashboard needs to open it. What it lists of the
//! moderation and the staff is read by who asks for it (`guild_full_state`), so that
//! the frame of the pages, which shows none of it, doesn't depend on them.
mod answer;
mod catalog;
mod discord;
mod preferences;
mod server_row;
mod settings;
mod trends;

pub use self::{
    answer::{ModuleLists, NoModeration, State},
    settings::runtime,
};

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base_discord::{DiscordError, server_content::server};

use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::{self, rights},
    journal,
    network::data_server,
};
use server_row::ServerRow;

/// The state the home page needs, without its lists, for the pages in Tera.
pub async fn overview(db: &ADb, member: &InGuild) -> Result<Option<Value>, DbErr> {
    let no_lists = |_, _| async { Ok::<_, DbErr>(ModuleLists::<NoModeration, ()>::default()) };
    Box::pin(build(db, member, true, no_lists, |state| json!(state))).await
}

/// `None` for a server the database doesn't know. `read_lists` reads what the state
/// lists of the other modules, from the role of the moderators and from the id the data
/// of the server are under. `write` makes the answer of the state, which only borrows
/// what was read.
pub async fn build<Moderation, Article, Reading, Answer>(
    db: &ADb,
    member: &InGuild,
    overview: bool,
    read_lists: impl FnOnce(Option<String>, String) -> Reading,
    write: impl FnOnce(&State<'_, Moderation, Article>) -> Answer,
) -> Result<Option<Answer>, DbErr>
where
    Reading: Future<Output = Result<ModuleLists<Moderation, Article>, DbErr>>,
{
    let (id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let access = member.access;
    let row = guild::Entity::find_by_id(id).into_partial_model::<ServerRow>();
    // Without Discord, the page still opens with what the database holds.
    let (known, data_id, server, me) = tokio::join!(
        features::of_row(db, id, row.one(db)),
        data_server(db, id),
        server::server(id),
        server::member(id, user_id),
    );
    let Some((guild, stored, running)) = known? else {
        return Ok(None);
    };
    let server = server.map_err(warn).ok();
    let me = me.map_err(warn).ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let me = me
        .as_deref()
        .and_then(Option::as_ref)
        .filter(|_| server.is_some());

    let days = trends::last_days();
    let (mut rights, runtime, journal, lists, stats, own_settings) = tokio::try_join!(
        rights::of_member(db, id, access, user_id, server, me, &stored),
        settings::runtime(db, id),
        journal::latest(db, id, overview),
        read_lists(guild.moderator_role_id.clone(), data_id),
        trends::stats(db, id, &days),
        settings::own_settings(db, id),
    )?;
    rights.insert(
        "ticket_reviews".to_string(),
        rights::ticket_reviews(
            guild.ticket_satisfaction_log_channel_id.as_deref(),
            server,
            me,
        ),
    );
    let known = answer::Known {
        member,
        overview,
        guild: &guild,
        running: &running,
        server,
        me,
        rights: &rights,
        runtime: &runtime,
        journal: &journal,
        lists: &lists,
        days: &days,
        stats: &stats,
        own_settings: &own_settings,
    };
    Ok(Some(write(&known.state())))
}

fn warn(error: DiscordError) {
    tracing::warn!(%error, "serveur Discord illisible");
}
