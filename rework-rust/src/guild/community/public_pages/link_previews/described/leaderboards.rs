//! The public leaderboards of a server, and where one member stands in the
//! one of the levels.
use runique::prelude::*;

use super::{
    super::page::{Description, picture_of},
    server_pages::Shown,
};
use base_discord_people::identities;
use base_writing::format::is_discord_id;
use entities_community_life::clan;
use entities_progression::member_level;
use guild_core::network::data_server_of;

const PICTURE_SIZE: u16 = 64;

#[derive(Clone, Copy)]
pub enum Ranked<'a> {
    Levels { member: Option<&'a str> },
    Prestige,
    Clans,
    Rpg,
}

impl Ranked<'_> {
    fn title(self) -> &'static str {
        match self {
            Self::Levels { .. } => "og_leaderboard_title_leveling",
            Self::Prestige => "og_leaderboard_title_prestige",
            Self::Clans => "og_leaderboard_title_clan",
            Self::Rpg => "og_leaderboard_title_rpg",
        }
    }
}

/// The leaderboard the page `rest` of a server shows, and the member it is
/// opened on: named in the path, or `searched`.
pub fn asked<'a>(rest: &[&'a str], searched: Option<&'a str>) -> Option<Ranked<'a>> {
    match rest {
        ["leveling", "classement", id] if is_discord_id(id) => {
            Some(Ranked::Levels { member: Some(*id) })
        }
        ["leveling", "classement"] => Some(Ranked::Levels { member: searched }),
        ["prestige", "classement"] => Some(Ranked::Prestige),
        ["leveling", "clan"] | ["clan"] | ["clan-rpg"] => Some(Ranked::Clans),
        ["rpg"] => Some(Ranked::Rpg),
        _ => None,
    }
}

/// The preview of a leaderboard. Its numbers out of reach only cost what they
/// tell: the link keeps its title.
pub async fn page(db: &ADb, path: &str, shown: &Shown<'_>, ranked: Ranked<'_>) -> Description {
    let numbered = match ranked {
        Ranked::Levels {
            member: Some(member),
        } => match of_member(db, shown, member).await {
            Ok(Some(description)) => return description,
            Ok(None) => version_of(db, shown, ranked).await,
            Err(error) => Err(error),
        },
        _ => version_of(db, shown, ranked).await,
    };
    let version = numbered.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id = shown.id, "classement illisible pour l'aperçu");
        "0".to_string()
    });
    let title = shown.said(ranked.title(), &[]);
    Description {
        text: shown.said("og_leaderboard_desc", &[]),
        picture: Some(picture_of(path, &version)),
        picture_text: title.clone(),
        title,
        ..shown.usual()
    }
}

/// What changes with the leaderboard: a network keeps a picture it has seen.
async fn version_of(db: &ADb, shown: &Shown<'_>, ranked: Ranked<'_>) -> Result<String, DbErr> {
    if matches!(ranked, Ranked::Clans | Ranked::Rpg) {
        let clans = search!(clan::Entity => GuildId eq shown.data_id.as_str())
            .count(db)
            .await?;
        return Ok(clans.to_string());
    }
    let level_data_id = data_server_of(db, shown.id, member_level::Entity).await;
    let ranked_members = search!(member_level::Entity => GuildId eq level_data_id.as_str())
        .count(db)
        .await?;
    if matches!(ranked, Ranked::Prestige) {
        return Ok(ranked_members.to_string());
    }
    let first = search!(member_level::Entity => GuildId eq level_data_id, desc Xp)
        .first(db)
        .await?;
    let best = first.map_or(0, |first| first.xp);
    Ok(format!("{ranked_members}-{best}"))
}

/// Where the member stands, and what separates them from the next place.
/// `None` for who has no level on the server.
async fn of_member(
    db: &ADb,
    shown: &Shown<'_>,
    member: &str,
) -> Result<Option<Description>, DbErr> {
    let data_id = data_server_of(db, shown.id, member_level::Entity).await;
    let data_id = data_id.as_str();
    let standing = search!(member_level::Entity => GuildId eq data_id, UserId eq member)
        .first(db)
        .await?;
    let Some(standing) = standing else {
        return Ok(None);
    };
    let own_xp = standing.xp;
    let (total, before, next) = tokio::try_join!(
        search!(member_level::Entity => GuildId eq data_id).count(db),
        search!(member_level::Entity => GuildId eq data_id, Xp gt own_xp).count(db),
        search!(member_level::Entity => GuildId eq data_id, Xp gt own_xp, asc Xp).first(db),
    )?;
    let rank = before + 1;
    let user = name_of_member(db, shown, member).await;
    let number = |number: i64| shown.number(number);
    let (rank_text, total_text) = (number(rank as i64), number(total as i64));
    let (level, xp) = (
        number(i64::from(standing.level)),
        number(i64::from(standing.xp)),
    );
    let values = vec![
        ("user", user.as_str()),
        ("rank", rank_text.as_str()),
        ("level", level.as_str()),
        ("xp", xp.as_str()),
        ("total", total_text.as_str()),
    ];
    let title = shown.said("og_leaderboard_member_title", &values);
    let text = match next {
        Some(next) => {
            let gap = Ord::max(1, i64::from(next.xp) - i64::from(standing.xp));
            let (gap, next_rank) = (number(gap), number(before as i64));
            let mut chasing = values.clone();
            chasing.extend([("gap", gap.as_str()), ("nextRank", next_rank.as_str())]);
            shown.said("og_leaderboard_member_desc_chasing", &chasing)
        }
        None => shown.said("og_leaderboard_member_desc_leader", &values),
    };
    let path = format!("/{}/leveling/classement/{member}", shown.id);
    let version = format!("{rank}-{}-{total}", standing.xp);
    Ok(Some(Description {
        text,
        picture: Some(picture_of(&path, &version)),
        picture_text: title.clone(),
        title,
        ..shown.usual()
    }))
}

async fn name_of_member(db: &ADb, shown: &Shown<'_>, member: &str) -> String {
    let known = identities::of_members(db, shown.id, &[member], PICTURE_SIZE)
        .await
        .inspect_err(|error| tracing::warn!(%error, member, "nom du membre illisible"))
        .unwrap_or_default();
    let name = known.get(member).map(|who| who.name.clone());
    name.filter(|name| !name.is_empty()).unwrap_or_else(|| {
        let word = if shown.lang.code() == "fr" {
            "Membre"
        } else {
            "Member"
        };
        // An identifier only holds digits.
        format!("{word} {}", &member[member.len().saturating_sub(4)..])
    })
}
