//! The identities asked of Discord, and those written down.
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};

use super::{IMAGE_SIZE, Identity, shown_tag};
use base_cache::{member_directory::ServerTag, unknown_accounts};
use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::server::{self, User},
};
use base_discord_people::identities::{account_avatar, avatar_of, most_asked};
use base_scheduling::background::run_in_background;
use base_writing::format::iso_date;
use entities_servers::member_profile::{Column, Entity};
use sea_query::CaseStatement;

/// A slow answer of Discord doesn't hold the page back.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// What Discord says of an identifier.
enum Asked {
    Found(Identity),
    /// No such account.
    Unknown,
    /// Discord didn't answer: it will be asked again.
    Unanswered,
}

/// Who `user_ids` are according to Discord, asked about a few of them at a
/// time and never about those it is known not to have.
pub(super) async fn ask_discord(
    engine: &AEngine,
    guild_id: &str,
    user_ids: &[&str],
) -> HashMap<String, Identity> {
    let unknown = unknown_accounts::unknown_among(engine, user_ids).await;
    let mut answers = JoinSet::new();
    let to_ask = user_ids.iter().filter(|id| !unknown.contains(**id));
    for user_id in to_ask.take(most_asked()) {
        let (guild_id, user_id) = (guild_id.to_string(), (*user_id).to_string());
        answers.spawn(async move {
            let asked = tokio::time::timeout(LONGEST_WAIT, ask_one(&guild_id, &user_id)).await;
            let answer = match asked {
                Ok(Ok(answer)) => answer,
                Ok(Err(error)) => {
                    tracing::warn!(%error, %user_id, "membre sans nom : Discord ne répond pas");
                    Asked::Unanswered
                }
                Err(_) => Asked::Unanswered,
            };
            (user_id, answer)
        });
    }

    let mut identities = HashMap::new();
    while let Some(answer) = answers.join_next().await {
        match answer {
            Ok((user_id, Asked::Found(identity))) => {
                identities.insert(user_id, identity);
            }
            Ok((user_id, Asked::Unknown)) => unknown_accounts::remember(engine, &user_id).await,
            Ok((_, Asked::Unanswered)) | Err(_) => {}
        }
    }
    identities
}

async fn ask_one(guild_id: &str, user_id: &str) -> Result<Asked, DiscordError> {
    let member = server::member(guild_id, user_id).await?;
    if let Some(member) = (*member).as_ref() {
        return Ok(Asked::Found(Identity {
            username: member.user.username.clone(),
            display_name: member.shown_name().to_string(),
            avatar_url: avatar_of(guild_id, member, IMAGE_SIZE),
            server_tag: live_tag(&member.user),
            boosting_since: member.premium_since.as_deref().map(as_iso_date),
        }));
    }
    // Someone who left: only their account can still name them.
    let Some(account) = server::ask_user(user_id).await? else {
        return Ok(Asked::Unknown);
    };
    let name = account.global_name.as_ref().unwrap_or(&account.username);
    Ok(Asked::Found(Identity {
        display_name: name.clone(),
        avatar_url: account_avatar(&account, IMAGE_SIZE),
        server_tag: live_tag(&account),
        boosting_since: None,
        username: account.username,
    }))
}

/// A date of Discord, written as those of the database.
fn as_iso_date(date: &str) -> String {
    DateTime::parse_from_rfc3339(date)
        .map_or_else(|_| date.to_string(), |date| iso_date(&date.naive_utc()))
}

fn live_tag(account: &User) -> Option<ServerTag> {
    let (guild_id, tag, badge) = account.server_tag()?;
    Some(shown_tag(guild_id, tag, badge))
}

/// Writes the names just found aside: the answer doesn't wait for it.
pub(crate) fn keep_names(engine: &AEngine, data_id: String, found: &HashMap<String, Identity>) {
    if found.is_empty() {
        return;
    }
    let names = found
        .iter()
        .map(|(user_id, identity)| Name {
            user_id: user_id.clone(),
            username: identity.username.clone(),
            display_name: identity.display_name.clone(),
            avatar_url: identity.avatar_url.clone(),
        })
        .collect();
    let db = engine.db.clone();
    run_in_background("noms des membres", async move {
        write_names(&db, &data_id, names).await
    });
}

/// The name to write for a member.
struct Name {
    user_id: String,
    username: String,
    display_name: String,
    avatar_url: Option<String>,
}

/// Names the lines that have no name; one already there is never replaced.
async fn write_names(db: &ADb, data_id: &str, names: Vec<Name>) -> Result<(), DbErr> {
    let user_ids: Vec<String> = names.iter().map(|name| name.user_id.clone()).collect();
    let (mut usernames, mut shown_names, mut avatars) = (
        CaseStatement::new(),
        CaseStatement::new(),
        CaseStatement::new(),
    );
    for name in names {
        let of_member = Column::UserId.eq(name.user_id);
        usernames = usernames.case(of_member.clone(), Expr::value(name.username));
        shown_names = shown_names.case(of_member.clone(), Expr::value(name.display_name));
        avatars = avatars.case(of_member, Expr::value(name.avatar_url));
    }
    Entity::update_many()
        .col_expr(Column::Username, usernames.into())
        .col_expr(Column::DisplayName, shown_names.into())
        .col_expr(Column::AvatarUrl, avatars.into())
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(user_ids))
        .filter(Column::Username.is_null())
        .exec(db)
        .await?;
    Ok(())
}
