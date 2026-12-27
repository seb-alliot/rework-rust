//! `GET /economy/titles`: the titles players wear, and who owns each one.
use runique::prelude::Serialize;
use runique::prelude::*;
use sea_orm::{JoinType, RelationDef};

use crate::{WithRow, enter};
use base_database::whole_row::whole_row;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    rpg_profile as player, rpg_profile_title as owned,
    rpg_title::{Column, Entity},
};
use guild_core::{access::InGuild, network::data_server};

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

#[derive(Serialize)]
pub struct TitlesAnswer<'a> {
    pub titles: Vec<WithRow<TitleOwners<'a>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleOwners<'a> {
    pub owner_count: usize,
    pub owners: Vec<TitleOwner<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TitleOwner<'a> {
    pub user_id: &'a str,
    pub display_name: &'a str,
    pub obtained_at: String,
}

/// `GET /economy/titles`, by name.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let titles = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .order_by_asc(Column::Name)
        .all(db);
    let to_title: RelationDef = owned::Entity::belongs_to(Entity)
        .from(owned::Column::TitleId)
        .to(Column::Id)
        .into();
    let to_player: RelationDef = owned::Entity::belongs_to(player::Entity)
        .from(owned::Column::ProfileId)
        .to(player::Column::Id)
        .into();
    let owners = owned::Entity::find()
        .select_only()
        .column(owned::Column::TitleId)
        .column(player::Column::UserId)
        .column(owned::Column::ObtainedAt)
        .join(JoinType::InnerJoin, to_title)
        .join(JoinType::InnerJoin, to_player)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(String, String, NaiveDateTime)>()
        .all(db);
    let (titles, owners) = tokio::try_join!(titles, owners)?;

    let user_ids: HashSet<&str> = owners
        .iter()
        .map(|(_, user_id, _)| user_id.as_str())
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, &member.guild_id, &user_ids, PICTURE).await?;

    let mut owners_of: HashMap<&str, Vec<TitleOwner<'_>>> = HashMap::new();
    for (title_id, user_id, obtained_at) in &owners {
        let who = known.get(user_id);
        let name = who.and_then(Known::shown_here).unwrap_or(user_id);
        owners_of.entry(title_id).or_default().push(TitleOwner {
            user_id,
            display_name: name,
            obtained_at: iso_date(obtained_at),
        });
    }
    let titles = titles
        .iter()
        .map(|title| {
            let owners = owners_of.remove(title.id.as_str()).unwrap_or_default();
            WithRow {
                row: whole_row(title),
                more: TitleOwners {
                    owner_count: owners.len(),
                    owners,
                },
            }
        })
        .collect();
    Ok(Json(TitlesAnswer { titles }).into_response())
}
