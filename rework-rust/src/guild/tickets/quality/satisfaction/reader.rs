//! Who reads, and the names they may see.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    tokio::task::JoinSet,
    utils::aliases::ADb,
};
use sea_orm::DerivePartialModel;

use crate::TICKETS;
use base_discord::server_content::server;
use base_discord_people::{
    identities::{account_avatar, most_asked},
    present_members::usual_picture,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::{guild, member_profile as profile};
use entities_support::ticket_satisfaction::Entity;
use entities_team::staff_member as staff;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

/// The width discord.js asks for when none is given.
const PICTURE: u16 = 128;

/// How the reader sees the reviews.
pub(super) struct Reader {
    pub(super) data_id: String,
    /// The server hides who wrote them in the channel it publishes them in,
    /// and this reader has that channel only.
    without_authors: bool,
}

/// Lets in who has the section of the tickets, or sees the channel the reviews
/// are published in.
pub(super) async fn enter(db: &ADb, member: &InGuild) -> Result<Reader, Failure> {
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of_any_module(db, member).await?;
    let mut without_authors = false;
    if !member.access.can_manage_settings() && !sections.rights(TICKETS).can_view {
        let published: Option<(Option<String>, bool)> = guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::TicketSatisfactionLogChannelId,
                guild::Column::TicketSatisfactionLogAnonymous,
            ])
            .into_tuple()
            .one(db)
            .await?;
        let (channel_id, is_anonymous) = published.unwrap_or_default();
        let (server, me) = tokio::try_join!(
            server::server(guild_id),
            server::member(guild_id, &member.session.user_id)
        )?;
        let is_shown = match (&*server, &*me, channel_id) {
            (Some(server), Some(me), Some(channel_id)) => server.shows(&channel_id, me),
            _ => false,
        };
        if !is_shown {
            return Err(sections::closed(TICKETS));
        }
        without_authors = is_anonymous;
    }
    Ok(Reader {
        data_id: data_server(db, guild_id).await,
        without_authors,
    })
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
pub(super) struct Review {
    id: String,
    pub(super) rating: i32,
    pub(super) staff_id: Option<String>,
    pub(super) user_id: String,
    comment: Option<String>,
    created_at: NaiveDateTime,
    ticket_id: String,
}

pub(super) struct Person {
    username: Option<String>,
    shown_name: String,
    picture: Option<String>,
}

pub(super) type People = HashMap<String, Person>;

pub(super) fn shown_person(people: &People, user_id: &str) -> Value {
    people.get(user_id).map_or(Value::Null, |person| {
        json!({
            "userId": user_id,
            "username": person.username,
            "displayName": person.shown_name,
            "avatarUrl": person.picture,
        })
    })
}

impl Reader {
    /// A review with who wrote it, unless this reader isn't told.
    pub(super) fn shown(&self, review: &Review, people: &People) -> Value {
        let mut shown = json!({
            "id": review.id,
            "rating": review.rating,
            "staffId": review.staff_id,
            "userId": review.user_id,
            "comment": review.comment,
            "createdAt": iso_date(&review.created_at),
            "ticketId": review.ticket_id,
            "user": shown_person(people, &review.user_id),
        });
        if self.without_authors {
            shown["userId"] = Value::Null;
            shown["user"] = Value::Null;
        }
        shown
    }

    /// The same with who handled the ticket.
    pub(super) fn shown_with_staff(&self, review: &Review, people: &People) -> Value {
        let mut shown = self.shown(review, people);
        let staff = review.staff_id.as_deref();
        shown["staff"] = staff.map_or(Value::Null, |id| shown_person(people, id));
        shown
    }
}

/// The name, the account, its former form, the global name and the picture.
type Written = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

/// Who `user_ids` are: their profile, else their staff file, else Discord for
/// a few of those neither knows.
pub(super) async fn people(db: &ADb, data_id: &str, user_ids: &[&str]) -> Result<People, DbErr> {
    let user_ids: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !id.is_empty())
        .collect();
    if user_ids.is_empty() {
        return Ok(People::new());
    }
    let profiles = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::GlobalName,
            profile::Column::Username,
            profile::Column::UserTag,
            profile::Column::AvatarUrl,
        ])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple::<Written>()
        .all(db);
    let files = staff::Entity::find()
        .select_only()
        .columns([
            staff::Column::UserId,
            staff::Column::DisplayName,
            staff::Column::Username,
            staff::Column::UserTag,
            staff::Column::AvatarUrl,
        ])
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple::<(
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        )>()
        .all(db);
    let (profiles, files) = tokio::try_join!(profiles, files)?;

    let files = files
        .into_iter()
        .map(|(id, shown, name, tag, picture)| (id, shown, None, name, tag, picture));
    let mut people = People::new();
    // The profile comes last: it wins over the staff file.
    for (id, shown, global, username, tag, picture) in files.chain(profiles) {
        let names = [&shown, &global, &username, &tag];
        let name = names.into_iter().flatten().find(|name| !name.is_empty());
        let shown_name = name.cloned().unwrap_or_else(|| format!("Utilisateur {id}"));
        let picture = picture.filter(|address| !address.is_empty());
        let person = Person {
            username: username.or(tag),
            shown_name,
            picture: Some(picture.unwrap_or_else(|| usual_picture(&id))),
        };
        people.insert(id, person);
    }

    let mut asked = JoinSet::new();
    let unknown = user_ids.iter().filter(|id| !people.contains_key(**id));
    for id in unknown.take(most_asked()) {
        let id = (*id).to_owned();
        asked.spawn(async move { server::ask_user(&id).await });
    }
    while let Some(answer) = asked.join_next().await {
        let Ok(Ok(Some(user))) = answer else {
            continue;
        };
        let picture = account_avatar(&user, PICTURE);
        let global = user.global_name.clone().filter(|name| !name.is_empty());
        let person = Person {
            username: Some(user.username.clone()),
            shown_name: global.unwrap_or(user.username),
            picture: Some(picture.unwrap_or_else(|| usual_picture(&user.id))),
        };
        people.insert(user.id, person);
    }
    for id in user_ids {
        people.entry(id.to_owned()).or_insert_with(|| Person {
            username: None,
            shown_name: format!("Utilisateur {id}"),
            picture: None,
        });
    }
    Ok(people)
}
