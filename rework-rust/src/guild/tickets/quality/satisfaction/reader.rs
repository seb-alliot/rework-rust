//! Who reads, and the names they may see.
use runique::sea_orm::DerivePartialModel;
use runique::{
    aliases::ADb,
    prelude::{Serialize, *},
    tokio::task::JoinSet,
    translation::tf,
};

use crate::TICKETS;
use base_discord::server_content::server;
use base_discord_people::{
    identities::{account_avatar, most_asked},
    present_members::usual_picture,
};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_servers::{guild, member_profile as profile};
use entities_support::ticket_satisfaction::Entity;
use entities_team::staff_member as staff;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::{data_server, data_server_of},
};

/// The width discord.js asks for when none is given.
const PICTURE: u16 = 128;

/// How the reader sees the reviews.
pub(super) struct Reader {
    pub(super) guild_id: String,
    /// The server whose reviews this one uses.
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
        guild_id: guild_id.to_string(),
        data_id: data_server_of(db, guild_id, Entity).await,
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

/// Someone as the page shows them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPerson<'a> {
    user_id: &'a str,
    username: Option<&'a str>,
    display_name: &'a str,
    avatar_url: Option<&'a str>,
}

pub(super) fn shown_person<'a>(people: &'a People, user_id: &'a str) -> Option<ShownPerson<'a>> {
    people.get(user_id).map(|person| ShownPerson {
        user_id,
        username: person.username.as_deref(),
        display_name: &person.shown_name,
        avatar_url: person.picture.as_deref(),
    })
}

/// A review with who wrote it, `null` for a reader who isn't told.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownReview<'a> {
    id: &'a str,
    rating: i32,
    staff_id: Option<&'a str>,
    user_id: Option<&'a str>,
    comment: Option<&'a str>,
    created_at: IsoDate,
    ticket_id: &'a str,
    user: Option<ShownPerson<'a>>,
}

/// The same with who handled the ticket.
#[derive(Serialize)]
pub struct ReviewWithStaff<'a> {
    #[serde(flatten)]
    review: ShownReview<'a>,
    staff: Option<ShownPerson<'a>>,
}

impl Reader {
    pub(super) fn shown<'a>(&self, review: &'a Review, people: &'a People) -> ShownReview<'a> {
        let user_id = (!self.without_authors).then_some(review.user_id.as_str());
        ShownReview {
            id: &review.id,
            rating: review.rating,
            staff_id: review.staff_id.as_deref(),
            user_id,
            comment: review.comment.as_deref(),
            created_at: IsoDate(review.created_at),
            ticket_id: &review.ticket_id,
            user: user_id.and_then(|id| shown_person(people, id)),
        }
    }

    pub(super) fn shown_with_staff<'a>(
        &self,
        review: &'a Review,
        people: &'a People,
    ) -> ReviewWithStaff<'a> {
        let staff = review.staff_id.as_deref();
        ReviewWithStaff {
            review: self.shown(review, people),
            staff: staff.and_then(|id| shown_person(people, id)),
        }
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

/// The name of one member, as [`people`] finds it.
pub async fn name_of(db: &ADb, guild_id: &str, user_id: &str) -> Result<String, DbErr> {
    let mut found = people(db, guild_id, &[user_id]).await?;
    let person = found.remove(user_id);
    Ok(person.map_or_else(|| user_id.to_owned(), |person| person.shown_name))
}

/// Who `user_ids` are: their profile, else their staff file, else Discord for
/// a few of those neither knows.
pub(super) async fn people(db: &ADb, guild_id: &str, user_ids: &[&str]) -> Result<People, DbErr> {
    let user_ids: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !id.is_empty())
        .collect();
    if user_ids.is_empty() {
        return Ok(People::new());
    }
    let data_id = data_server(db, guild_id).await;
    let staff_data_id = data_server_of(db, guild_id, staff::Entity).await;
    let profiles = search!(profile::Entity => GuildId eq data_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::GlobalName,
            profile::Column::Username,
            profile::Column::UserTag,
            profile::Column::AvatarUrl,
        ])
        .into_tuple::<Written>()
        .all(db);
    let files = search!(staff::Entity => GuildId eq staff_data_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([
            staff::Column::UserId,
            staff::Column::DisplayName,
            staff::Column::Username,
            staff::Column::UserTag,
            staff::Column::AvatarUrl,
        ])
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
        let shown_name = name
            .cloned()
            .unwrap_or_else(|| tf("api.unnamed_user", &[&id]));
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
            shown_name: tf("api.unnamed_user", &[&id]),
            picture: None,
        });
    }
    Ok(people)
}
