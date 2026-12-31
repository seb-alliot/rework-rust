//! What leaves the member on the server: a warning, a silence, the quarantine.
use base_discord::rights::reach::BotReach;
use entities_sanctions::sanction::{self, SanctionType};
use guild_core::network::{data_server, data_server_of};
use guild_moderation::applied_sanctions::{
    Deed, Source, duration,
    jail::{self as quarantine, Release},
    linked_accounts::accounts_of,
    warnings::{self, REMINDER, Rules},
};

use super::{Asked, Done};
use crate::{stopped::Stopped, wording};

/// `weight`, from 0, a reminder, to 3.
pub async fn warn(asked: &Asked<'_>, weight: i32) -> Result<Done, Stopped> {
    let deed = Deed::Warn {
        weight: Some(weight),
    };
    asked.give(deed, None).await?;

    let (db, guild_id) = (asked.db(), asked.guild_id);
    let links_id = data_server(db, guild_id).await;
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let accounts = accounts_of(db, &links_id, &asked.target.id).await?;
    let rules = Rules::of(db, guild_id).await?;
    let warnings = warnings::of_accounts(db, &data_id, &accounts, rules).await?;

    let user = asked.mention();
    let mut embed = asked
        .success(
            "b1_warn_saved_title",
            "b1_warn_saved_desc",
            &[("user", &user)],
        )
        .await;
    asked.add_reason(&mut embed);
    let count = warnings.count.to_string();
    asked.add(&mut embed, "b1_total_warns", count, true);
    // A reminder changes neither: without its gravity, it would look like a failure.
    if warnings.score != warnings.count || weight == REMINDER {
        let score = warnings.score.to_string();
        let score = asked.said("b1_points", &[("score", &score)]);
        asked.add(&mut embed, "b1_weighted_score", score, true);
        let gravity = wording::gravity(weight, asked.call.lang);
        asked.add(&mut embed, "b1_gravity", gravity, true);
    }
    Ok(Done {
        embed,
        is_recorded: true,
    })
}

pub async fn time_out(asked: &Asked<'_>, written: &str) -> Result<Done, Stopped> {
    let absent = "b1_member_must_be_present_timeout";
    asked
        .must_be_here(BotReach::may_time_out, absent, "b1_cannot_timeout_member")
        .await?;
    let lasts = asked.duration(written)?;
    let given = asked.give(Deed::TimeOut { lasts }, None).await?;

    let user = asked.mention();
    let mut embed = asked
        .success(
            "b1_timeout_applied_title",
            "b1_timeout_applied_desc",
            &[("user", &user)],
        )
        .await;
    let lasts = duration::in_full(lasts, asked.call.lang);
    asked.add(&mut embed, "b1_duration", lasts, true);
    asked.add_reason(&mut embed);
    // The record is what has it renewed.
    if given.is_some() {
        let renewed = asked.said("b1_auto_followup_value", &[]);
        asked.add(&mut embed, "b1_auto_followup", renewed, false);
    }
    asked.add_id(&mut embed, given.as_ref());
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// Until somebody lifts it when no duration is `written`.
pub async fn jail(asked: &Asked<'_>, written: Option<&str>) -> Result<Done, Stopped> {
    let absent = "b1_member_must_be_present_jail";
    asked
        .must_be_here(BotReach::is_over, absent, "b1_cannot_jail_member")
        .await?;
    let written = written.filter(|written| !written.is_empty());
    let lasts = written.map(|written| asked.duration(written)).transpose()?;
    if !quarantine::is_set_up(asked.db(), asked.guild_id).await? {
        return Err(asked.refused("b1_action_impossible", "b1_jail_not_configured"));
    }
    let source = Source::Manual;
    let given = asked.give(Deed::Jail { lasts, source }, None).await?;

    let user = asked.mention();
    let mut embed = asked
        .success(
            "b1_jail_applied_title",
            "b1_jail_applied_desc",
            &[("user", &user)],
        )
        .await;
    let lasts = match lasts {
        Some(lasts) => duration::in_full(lasts, asked.call.lang),
        None => asked.said("b1_jail_permanent", &[]),
    };
    asked.add(&mut embed, "b1_duration", lasts, true);
    asked.add_reason(&mut embed);
    asked.add_id(&mut embed, given.as_ref());
    asked.clean_up(&mut embed, SanctionType::Jail).await;
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// Ends the quarantine. No report is asked for: nothing was given.
pub async fn release(asked: &Asked<'_>) -> Result<Done, Stopped> {
    let (db, guild_id) = (asked.db(), asked.guild_id);
    let by = [("mod", asked.moderator.tag.as_str())];
    let note = asked.said("x1_sanction_jail_release_note", &by);
    let reason_on_discord = asked.said("x1_sanction_jail_release_audit", &by);
    let release = Release {
        note: &note,
        reason_on_discord: Some(&reason_on_discord),
    };
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    if !quarantine::release(db, guild_id, &data_id, &asked.target.id, release).await? {
        return Err(asked.refused("b1_action_impossible", "b1_unjail_none"));
    }
    let user = asked.mention();
    let embed = asked
        .success(
            "b1_unjail_done_title",
            "b1_unjail_done_desc",
            &[("user", &user)],
        )
        .await;
    Ok(Done {
        embed,
        is_recorded: false,
    })
}
