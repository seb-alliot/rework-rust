//! `/clan historique`: who won a season that is over, and who carried each clan.
use std::cmp::Reverse;

use runique::prelude::*;

use super::lists::{Page, amount};
use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{checks::failures::Failed, screens::ranks::place};
use entities_community_life::{clan, clan_member_contribution as contribution};
use guild_clans::overview::{clans_of, points_of_clans};
use guild_progression::clans::WHOLE_CLAN;

const AMBER: u32 = 0xf5_9e0b;

/// The season asked for, the last one over when none is.
pub async fn shown(page: &Page<'_>) -> Result<Message, Failed> {
    let last = page.season - 1;
    if last < 1 {
        return Ok(Message::text(page.word("historique_none")));
    }
    let asked = page.call.integer("saison").unwrap_or(last.into());
    let season = i32::try_from(asked).ok();
    let Some(season) = season.filter(|season| (1..=last).contains(season)) else {
        let max = last.to_string();
        let why = page.worded("historique_invalid", &[("max", &max)]);
        return Ok(Message::text(why));
    };

    let db = &page.call.engine.db;
    let (clans, points) = tokio::try_join!(
        clans_of(db, &page.data_id),
        points_of_clans(db, &page.data_id, season),
    )?;
    let points_of = |clan: &clan::Model| points.get(&clan.id).copied().unwrap_or(0);
    let mut ranked: Vec<&clan::Model> = clans.iter().collect();
    ranked.sort_by_key(|clan| Reverse(points_of(clan)));
    let winner = ranked.first().filter(|clan| points_of(clan) > 0);

    let mut text = match winner {
        Some(clan) => {
            let xp = amount(points_of(clan));
            page.worded("history_winner", &[("name", &clan.name), ("xp", &xp)])
        }
        None => page.word("history_no_winner"),
    };
    text.push_str("\n\n");
    text.push_str(&page.word("history_ranking_title"));
    text.push('\n');
    if winner.is_some() {
        let emojis = Emojis::of_discord().await;
        for (rank, clan) in (1..).zip(&ranked) {
            let (place, xp) = (place(&emojis, rank), amount(points_of(clan)));
            text.push_str(&format!("{place} **{}** : `{xp} XP`\n", clan.name));
        }
    } else {
        text.push_str(&page.word("history_no_points"));
        text.push('\n');
    }

    text.push('\n');
    text.push_str(&page.word("history_top_contributors_title"));
    text.push('\n');
    let carriers = carriers(page, &clans, season).await?;
    if carriers.is_empty() {
        text.push_str(&page.word("history_no_contributors"));
    }
    text.push_str(&carriers);
    let title = [("season", season.to_string())];
    let title = title
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let title = page.worded("history_title", &title);
    Ok(Message::embed(Page::embed(AMBER, title, text)))
}

/// A line for who brought the most to each clan.
async fn carriers(page: &Page<'_>, clans: &[clan::Model], season: i32) -> Result<String, Failed> {
    let mut lines = String::new();
    for clan in clans {
        let first = search!(contribution::Entity =>
            GuildId eq &page.data_id, ClanId eq &clan.id, Season eq season,
            UserId ne WHOLE_CLAN, desc Xp)
        .first(&page.call.engine.db)
        .await?;
        let Some(first) = first else {
            continue;
        };
        let (name, xp) = (page.name_of(&first.user_id).await, amount(first.xp));
        let values = [("clan", clan.name.as_str()), ("user", &name), ("xp", &xp)];
        lines.push_str(&page.worded("history_contributor_line", &values));
        lines.push('\n');
    }
    Ok(lines)
}
