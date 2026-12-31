//! What an assault did, for who led it (`buildAssaultEmbed`).
use super::teams::Progressing;
use base_discord::requests::messages::Embed;
use base_writing::format::grouped_number;
use discord_game_screens::Seat;
use guild_economy::raids::assaults::{Blow, Report, Share};
use guild_progression::{characters::GUILDS, players::Playing};

/// An assault lasts up to thirty turns: the last ones are enough.
const SHOWN_BLOWS: usize = 6;
const SUCCESS: u32 = 0x57_f2_87;
const DANGER: u32 = 0xed_42_45;

pub(super) fn embed(seat: &Seat<'_>, report: &Report) -> Embed {
    let (raid, team, lang) = (&report.raid, &report.team, seat.call.lang);
    let about = [
        ("emoji", raid.boss_emoji.as_str()),
        ("boss", raid.boss_name.as_str()),
        ("team", team.team_name.as_str()),
    ];
    let damage = grouped_number(report.damage as i64, lang.code());
    let progress = team.progress(lang);
    let mut told = vec![
        seat.said_with("rpg_raid_assault_damage", &[("damage", &damage)]),
        seat.said_with("rpg_raid_assault_progress", &progress.with(&about[2..])),
    ];
    if !report.has_survived {
        told.push(seat.said("rpg_raid_assault_ko"));
    }

    let mut fields = Vec::new();
    let last = report.blows.len().saturating_sub(SHOWN_BLOWS);
    let blows = report.blows[last..].iter().map(|blow| written(seat, blow));
    let blows: Vec<String> = blows.collect();
    if !blows.is_empty() {
        fields.push((seat.said("rpg_raid_field_turns"), blows.join("\n"), false));
    }
    if report.is_killing_blow {
        let killed = seat.said_with("rpg_raid_killed_desc", &about);
        fields.push((seat.said("rpg_raid_killed_title"), killed, false));
    }
    if let Some(share) = &report.share {
        let share = earned(seat, share, raid.team_mode == GUILDS);
        fields.push((seat.said("rpg_raid_field_rewards"), share, false));
    }
    let left = report.assaults_left.to_string();
    Embed {
        title: seat.said_with("rpg_raid_assault_title", &about),
        description: Some(told.join("\n")),
        color: if report.is_killing_blow {
            SUCCESS
        } else {
            DANGER
        },
        fields,
        footer: Some(seat.said_with("rpg_raid_assault_left", &[("left", &left)])),
        ..Embed::default()
    }
}

fn written(seat: &Seat<'_>, blow: &Blow) -> String {
    let damage = blow.damage.to_string();
    let struck = [("dmg", damage.as_str())];
    if blow.is_players {
        return if blow.damage > 0.0 {
            seat.said_with("rpg_raid_turn_player", &struck)
        } else {
            seat.said("rpg_raid_turn_stunned")
        };
    }
    let Some((emoji, name)) = &blow.spell else {
        return seat.said_with("rpg_raid_turn_boss", &struck);
    };
    let spell = [
        ("emoji", emoji.as_str()),
        ("spell", name.as_str()),
        ("dmg", damage.as_str()),
    ];
    // Some spells only protect the boss: « for 0 » would look like a blow that missed.
    let text = if blow.damage > 0.0 {
        "rpg_raid_turn_spell"
    } else {
        "rpg_raid_turn_spell_effect"
    };
    seat.said_with(text, &spell)
}

fn earned(seat: &Seat<'_>, share: &Share, is_for_guild: bool) -> String {
    let (xp, coins) = (share.xp.to_string(), share.coins.to_string());
    let gains = [
        ("xp", xp.as_str()),
        ("coins", coins.as_str()),
        ("currency", seat.settings().currency_emoji.as_str()),
    ];
    let mut told = seat.said_with("rpg_raid_rewards_line", &gains);
    if share.points > 0 {
        let text = if is_for_guild {
            "rpg_raid_rewards_guild_xp"
        } else {
            "rpg_raid_rewards_points"
        };
        told.push('\n');
        told.push_str(&seat.said_with(text, &[("points", &share.points.to_string())]));
    }
    told
}
