//! The public pages of a server: its giveaways, its news, its leaderboards.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{
    super::page::{Description, picture_of, said},
    is_id, leaderboards, name_of,
};
use base_writing::format::grouped_number;
use entities_community_life::giveaway;
use guild_core::{language::chosen, network::data_server};

const MINUTES_A_DAY: i64 = 24 * 60;
const MILLIS_AN_HOUR: i64 = 3_600_000;

/// The server of the page, as its previews name it.
pub struct Shown<'a> {
    pub id: &'a str,
    /// The server its data are kept on.
    pub data_id: String,
    pub name: String,
    pub lang: Lang,
}

impl Shown<'_> {
    /// `text` of the bot, the name of the server among its values.
    pub fn said(&self, text: &str, values: &[(&str, &str)]) -> String {
        let mut all = vec![("guild", self.name.as_str())];
        all.extend_from_slice(values);
        said(&self.lang, text, &all)
    }

    pub fn number(&self, number: i64) -> String {
        grouped_number(number, self.lang.code())
    }

    /// What every page of the server says.
    pub fn usual(&self) -> Description {
        Description {
            picture_text: self.name.clone(),
            author: Some(self.name.clone()),
            ..Description::usual(self.lang)
        }
    }
}

/// The page `rest` of the server; `member` is the one its search names.
pub async fn page(
    db: &ADb,
    path: &str,
    guild_id: &str,
    rest: &[&str],
    member: Option<&str>,
) -> Result<Option<Description>, DbErr> {
    let ranked = leaderboards::asked(rest, member);
    if ranked.is_none() && !matches!(rest, ["news"] | ["giveaways", ..]) {
        return Ok(None);
    }
    let shown = Shown {
        id: guild_id,
        data_id: data_server(db, guild_id).await,
        name: name_of(guild_id).await,
        lang: chosen(db, guild_id).await,
    };
    if let Some(ranked) = ranked {
        return Ok(Some(leaderboards::page(db, path, &shown, ranked).await));
    }
    match rest {
        ["giveaways"] => draws(db, path, &shown).await.map(Some),
        ["giveaways", id, ..] => draw(db, path, &shown, id).await,
        _ => Ok(Some(Description {
            title: shown.said("og_news_title", &[]),
            text: shown.said("og_news_desc", &[]),
            picture: Some(picture_of(path, "v1")),
            kind: "article",
            ..shown.usual()
        })),
    }
}

/// The giveaways of the server, with how many are running.
async fn draws(db: &ADb, path: &str, shown: &Shown<'_>) -> Result<Description, DbErr> {
    let data_id = shown.data_id.as_str();
    let running = search!(giveaway::Entity => GuildId eq data_id, Ended eq false)
        .count(db)
        .await?;
    let count = shown.number(running as i64);
    Ok(Description {
        title: shown.said("og_giveaways_title", &[]),
        text: shown.said("og_giveaways_desc", &[("count", &count)]),
        picture: Some(picture_of(path, &running.to_string())),
        ..shown.usual()
    })
}

/// One giveaway: the time left, or that it is over.
async fn draw(
    db: &ADb,
    path: &str,
    shown: &Shown<'_>,
    id: &str,
) -> Result<Option<Description>, DbErr> {
    if !is_id(id) {
        return Ok(None);
    }
    let data_id = shown.data_id.as_str();
    let found = search!(giveaway::Entity => Id eq id, GuildId eq data_id)
        .first(db)
        .await?;
    let Some(draw) = found else {
        return Ok(None);
    };
    let now = Utc::now();
    let left = (draw.ends_at.and_utc() - now).num_milliseconds();
    let is_over = draw.ended || left <= 0;
    let text = if is_over {
        shown.said("og_giveaway_desc_ended", &[])
    } else {
        let entrants = draw.participants.as_ref().map_or(0, Vec::len);
        let entrants = shown.number(entrants as i64);
        let left = time_left(left, &shown.lang);
        let values = [
            ("remaining", left.as_str()),
            ("participants", entrants.as_str()),
        ];
        shown.said("og_giveaway_desc", &values)
    };
    // The time left grows old: its picture changes every hour.
    let moment = if is_over {
        "ended".to_string()
    } else {
        (now.timestamp_millis() / MILLIS_AN_HOUR).to_string()
    };
    let changed_at = draw.updated_at.and_utc().timestamp_millis();
    let title = shown.said("og_giveaway_title", &[("prize", &draw.prize)]);
    Ok(Some(Description {
        text,
        picture: Some(picture_of(path, &format!("{changed_at}-{moment}"))),
        picture_text: title.clone(),
        title,
        kind: "article",
        ..shown.usual()
    }))
}

/// `2 j 4 h`, `3 h 5 min`, `18 min`.
fn time_left(millis: i64, lang: &Lang) -> String {
    let minutes = (millis + 30_000) / 60_000;
    let (days, hours) = (minutes / MINUTES_A_DAY, minutes % MINUTES_A_DAY / 60);
    let minutes = minutes % 60;
    let day = if lang.code() == "fr" { "j" } else { "d" };
    match (days, hours, minutes) {
        (0, 0, _) => format!("{} min", Ord::max(1, minutes)),
        (0, _, 0) => format!("{hours} h"),
        (0, _, _) => format!("{hours} h {minutes} min"),
        (_, 0, _) => format!("{days} {day}"),
        _ => format!("{days} {day} {hours} h"),
    }
}
