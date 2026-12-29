//! `GET /giveaways`: every draw of the server, with the names of who started
//! them and of who won.
use std::borrow::Cow;

use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::tf};

use super::{Doing, enter, manages_draws};
use base_database::whole_row::whole_row;
use base_discord_people::{
    identities::once_each,
    present_members::{Known, known_members},
};
use base_web::response::Failure;
use entities_community_life::giveaway::Entity;
use guild_core::access::InGuild;

/// The size of the pictures, in pixels.
pub(crate) const PICTURE: u16 = 128;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile<'a> {
    pub user_id: &'a str,
    pub username: Option<&'a str>,
    pub display_name: Cow<'a, str>,
    pub avatar_url: Option<&'a str>,
}

/// Who `user_id` is, by their identifier for someone unknown.
pub(crate) fn profile<'a>(user_id: &'a str, known: &'a HashMap<String, Known>) -> Profile<'a> {
    let who = known.get(user_id);
    let name = who.and_then(Known::shown_name);
    let unnamed = || tf("api.unnamed_user", &[user_id]).into();
    Profile {
        user_id,
        username: who.and_then(Known::account_name),
        display_name: name.map_or_else(unnamed, Cow::Borrowed),
        avatar_url: who
            .and_then(Known::picture)
            .filter(|picture| !picture.is_empty()),
    }
}

pub(crate) fn profiles<'a>(
    user_ids: impl IntoIterator<Item = &'a String>,
    known: &'a HashMap<String, Known>,
) -> Vec<Profile<'a>> {
    let user_ids = user_ids.into_iter();
    user_ids.map(|user_id| profile(user_id, known)).collect()
}

/// A draw, whole, with who it names.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDraw<'a> {
    #[serde(flatten)]
    pub row: Value,
    pub creator_profile: Option<Profile<'a>>,
    pub winner_profiles: Vec<Profile<'a>>,
    pub pending_winner_profiles: Vec<Profile<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanManageAnswer<'a> {
    pub can_manage: bool,
    pub giveaways: Vec<ListedDraw<'a>>,
}

/// `GET /giveaways`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let draws = search!(Entity => GuildId eq data_id, desc CreatedAt)
        .all(db)
        .await?;
    let user_ids = once_each(draws.iter().flat_map(|draw| {
        let winners = draw.winners.iter().chain(&draw.pending_winners).flatten();
        winners.chain(&draw.created_by_id).map(String::as_str)
    }));
    // The roles that run the draws open the buttons: the page must know.
    let may_run = async {
        member.access.can_manage_settings() || manages_draws(db, &member).await.unwrap_or(false)
    };
    let (known, may_run) = tokio::join!(
        known_members(db, &member.guild_id, &user_ids, PICTURE),
        may_run
    );
    let known = known?;

    let draws = draws.iter().map(|draw| {
        let creator = draw.created_by_id.as_deref().filter(|id| !id.is_empty());
        ListedDraw {
            row: whole_row(draw),
            creator_profile: creator.map(|id| profile(id, &known)),
            winner_profiles: profiles(draw.winners.iter().flatten(), &known),
            pending_winner_profiles: profiles(draw.pending_winners.iter().flatten(), &known),
        }
    });
    Ok(Json(CanManageAnswer {
        can_manage: may_run,
        giveaways: draws.collect(),
    })
    .into_response())
}
