//! The draws as their public page shows them.
use std::borrow::Cow;

use runique::sea_orm::Condition;
use runique::{prelude::*, translation::tf};

use base_discord_people::{
    identities::once_each,
    present_members::{Known, known_members},
};
use base_writing::format::iso_date;
use entities_community_life::giveaway::Model;
use entities_games::rpg_item as item;
use guild_core::network::data_server_of;

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// What the message on Discord tells apart by its colour.
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Active,
    PendingValidation,
    Validated,
    Ended,
}

impl Status {
    fn of(draw: &Model) -> Self {
        if !draw.ended {
            Self::Active
        } else if draw.validation_status == "PENDING" {
            Self::PendingValidation
        } else if draw.need_validation {
            Self::Validated
        } else {
            Self::Ended
        }
    }
}

/// Who won, as the message on Discord says: those drawn count from the moment
/// they are announced, before the staff agrees.
fn announced(draw: &Model) -> &[String] {
    let winners = match Status::of(draw) {
        Status::PendingValidation => &draw.pending_winners,
        _ => &draw.winners,
    };
    winners.as_deref().unwrap_or_default()
}

/// Who started the draw, when it is known.
fn creator(draw: &Model) -> Option<&str> {
    draw.created_by_id.as_deref().filter(|id| !id.is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Person<'a> {
    user_id: &'a str,
    display_name: Cow<'a, str>,
    avatar_url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rewards<'a> {
    xp: i32,
    coins: i32,
    item_id: Option<&'a str>,
    item_name: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicDraw<'a> {
    id: &'a str,
    prize: &'a str,
    description: Option<&'a str>,
    status: Status,
    ended: bool,
    need_validation: bool,
    winner_count: i32,
    participant_count: usize,
    ends_at: String,
    created_at: String,
    channel_id: &'a str,
    message_url: Option<String>,
    creator: Option<Person<'a>>,
    winners: Vec<Person<'a>>,
    /// The winners shown still wait for the staff.
    winners_pending: bool,
    rewards: Rewards<'a>,
}

/// The names of the items `item_ids`, by identifier: those of the server and
/// those the game ships with.
async fn item_names(
    db: &ADb,
    guild_id: &str,
    item_ids: HashSet<&str>,
) -> Result<HashMap<String, String>, DbErr> {
    if item_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let data_id = data_server_of(db, guild_id, item::Entity).await;
    let whose = Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id));
    let names = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Name])
        .filter(item::Column::Id.is_in(item_ids))
        .filter(whose)
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
    Ok(names.into_iter().collect())
}

/// Draws, with who and what they name.
pub(super) struct ShownDraws {
    rows: Vec<Model>,
    known: HashMap<String, Known>,
    items: HashMap<String, String>,
}

impl ShownDraws {
    pub(super) async fn of(db: &ADb, guild_id: &str, rows: Vec<Model>) -> Result<Self, DbErr> {
        let user_ids = once_each(rows.iter().flat_map(|draw| {
            let winners = announced(draw).iter().map(String::as_str);
            creator(draw).into_iter().chain(winners)
        }));
        let item_ids: HashSet<&str> = rows
            .iter()
            .filter_map(|draw| draw.rpg_item_id.as_deref())
            .filter(|id| !id.is_empty())
            .collect();
        let (known, items) = tokio::try_join!(
            known_members(db, guild_id, &user_ids, PICTURE),
            item_names(db, guild_id, item_ids),
        )?;
        Ok(Self { rows, known, items })
    }

    pub(super) fn draws(&self, guild_id: &str) -> impl Iterator<Item = PublicDraw<'_>> {
        self.rows.iter().map(move |draw| self.draw(guild_id, draw))
    }

    fn person<'a>(&'a self, user_id: &'a str) -> Person<'a> {
        let who = self.known.get(user_id);
        let name = who.and_then(Known::shown_name);
        let picture = who.and_then(Known::picture);
        Person {
            user_id,
            display_name: name
                .map_or_else(|| tf("api.unnamed_user", &[user_id]).into(), Cow::Borrowed),
            avatar_url: picture.filter(|url| !url.is_empty()),
        }
    }

    fn draw<'a>(&'a self, guild_id: &str, draw: &'a Model) -> PublicDraw<'a> {
        let status = Status::of(draw);
        let channel_id = draw.channel_id.as_str();
        let message_id = draw.message_id.as_deref().filter(|id| !id.is_empty());
        let item_id = draw.rpg_item_id.as_deref();
        let winners = announced(draw).iter();
        PublicDraw {
            id: &draw.id,
            prize: &draw.prize,
            description: draw.description.as_deref(),
            status,
            ended: draw.ended,
            need_validation: draw.need_validation,
            winner_count: draw.winner_count,
            participant_count: draw.participants.as_ref().map_or(0, Vec::len),
            ends_at: iso_date(&draw.ends_at),
            created_at: iso_date(&draw.created_at),
            channel_id,
            message_url: message_id
                .map(|id| format!("https://discord.com/channels/{guild_id}/{channel_id}/{id}")),
            creator: creator(draw).map(|id| self.person(id)),
            winners: winners.map(|id| self.person(id)).collect(),
            winners_pending: status == Status::PendingValidation,
            rewards: Rewards {
                xp: draw.rpg_xp,
                coins: draw.rpg_coins,
                item_id,
                item_name: item_id
                    .and_then(|id| self.items.get(id))
                    .map(String::as_str),
            },
        }
    }
}
