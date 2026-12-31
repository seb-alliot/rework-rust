//! The sanction a table of the server gives to one more offence.
// Bot: sanctionTableService.ts, `applyProgressiveSanction`.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_discord::rights::reach::BotReach;
use entities_sanctions::{sanction, sanction_tier::SanctionType as Action};
use guild_core::network::data_server_of;
use guild_moderation::{
    applied_sanctions::{Deed, softban::softban},
    repeat_offences::{next_tier, tables::ShownTier},
};

use super::{Asked, Done, sent_away::stopped_softban};
use crate::{stopped::Stopped, wording};

/// What a tier lasts when it doesn't say it, in seconds.
const USUAL_SILENCE: i32 = 3_600;
const USUAL_BAN: i32 = 86_400;

/// The next sanction of the table `name`, or the one of the level `forced`.
pub async fn progressive(
    mut asked: Asked<'_>,
    name: &str,
    forced: Option<i64>,
) -> Result<Done, Stopped> {
    let (db, guild_id) = (&asked.call.engine.db, asked.guild_id);
    let data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let user_id = &asked.target.id;
    let found = next_tier::next(db, guild_id, &data_id, user_id, name, forced).await?;
    let Some(next) = found else {
        return Err(Stopped::Told(
            asked.said("x8_sanctiontable_table_missing", &[("name", name)]),
        ));
    };
    let level = next.level.to_string();
    asked.reason = reason_of(&asked, &next, &level);

    let (action, weight) = match &next.tier {
        Some(tier) => (tier.action.db_value(), tier.weight),
        None => (Action::Warn.db_value(), 1),
    };
    let given = match &next.tier {
        Some(tier) => apply_tier(&asked, tier).await?,
        None => {
            let deed = Deed::Warn { weight: Some(1) };
            asked.give(deed, None).await?
        }
    };
    if let Some(given) = &given {
        // The sanction is given: failing to link it to its table doesn't undo it.
        if let Err(error) = link_to_table(db, given, &next.table_id).await {
            let sanction = &given.id;
            tracing::error!(%error, sanction, "sanction non rattachée à son tableau");
        }
    }

    let lang = asked.call.lang;
    let user = asked.mention();
    let about = [("user", user.as_str()), ("table", &next.table_name)];
    let title = "b1_progressive_applied_title";
    let mut embed = asked
        .success(title, "b1_progressive_applied_desc", &about)
        .await;
    let is_forced = forced.is_some_and(|level| level != 0);
    let forced = if is_forced {
        asked.said("b1_bypass_forced", &[("level", &level)])
    } else {
        String::new()
    };
    let weight = given.as_ref().map_or(weight, |given| given.weight);
    let applied = format!(
        "{} {}{forced}",
        wording::emoji(action),
        wording::tier(action, weight, lang)
    );
    asked.add(&mut embed, "b1_applied_sanction", applied, true);
    asked.add(&mut embed, "b1_tier_reached", format!("T{level}"), true);
    asked.add_reason(&mut embed);
    asked.add_id(&mut embed, given.as_ref());
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// The reason the tier gives, else the name of the table and the level, then what the
/// moderator wrote.
fn reason_of(asked: &Asked<'_>, next: &next_tier::Next, level: &str) -> String {
    let own = asked.reason.trim();
    let of_tier = next.tier.as_ref();
    let of_tier = of_tier.and_then(|tier| tier.custom_reason.as_deref());
    match of_tier.filter(|reason| !reason.is_empty()) {
        Some(reason) if own.is_empty() => reason.to_string(),
        Some(reason) => format!("{reason} | {own}"),
        None => {
            let about = [("table", next.table_name.as_str()), ("level", level)];
            let tag = asked.said("x8_sanctiontable_tier_tag", &about);
            if own.is_empty() {
                tag
            } else {
                format!("{tag} {own}")
            }
        }
    }
}

async fn apply_tier(
    asked: &Asked<'_>,
    tier: &ShownTier,
) -> Result<Option<sanction::Model>, Stopped> {
    let told = |key: &str| Stopped::Told(asked.said(key, &[]));
    let signed = |key: &str| {
        let by = asked.said(key, &[("tag", &asked.moderator.tag)]);
        format!("{} | {by}", asked.reason)
    };
    let lasting =
        |usual: i32| TimeDelta::seconds(i64::from(tier.duration_seconds.unwrap_or(usual)));
    if matches!(tier.action, Action::TempBan | Action::Ban | Action::Softban)
        && !asked.may_be_banned().await?
    {
        return Err(told(match tier.action {
            Action::Softban => "x8_sanctiontable_cannot_softban",
            _ => "x8_sanctiontable_cannot_ban",
        }));
    }
    let given = match tier.action {
        Action::Warn => {
            let weight = Some(tier.weight);
            asked.give(Deed::Warn { weight }, None).await?
        }
        Action::Timeout => {
            let Some(member) = &asked.member else {
                return Err(told("x8_sanctiontable_member_required_timeout"));
            };
            if !BotReach::on(asked.guild_id).await?.may_time_out(member) {
                return Err(told("x8_sanctiontable_cannot_timeout"));
            }
            let lasts = lasting(USUAL_SILENCE);
            asked.give(Deed::TimeOut { lasts }, None).await?
        }
        Action::Kick => {
            let Some(member) = &asked.member else {
                return Err(told("x8_sanctiontable_member_required_kick"));
            };
            if !BotReach::on(asked.guild_id).await?.may_kick(member) {
                return Err(told("x8_sanctiontable_cannot_kick"));
            }
            let reason = signed("x8_sanctiontable_moderator");
            asked.give(Deed::Kick, Some(&reason)).await?
        }
        Action::TempBan | Action::Ban => {
            let is_temporary = matches!(tier.action, Action::TempBan);
            let deed = Deed::Ban {
                lasts: is_temporary.then(|| lasting(USUAL_BAN)),
                erased_seconds: 0,
            };
            let reason = signed("x8_sanctiontable_moderator");
            asked.give(deed, Some(&reason)).await?
        }
        Action::Softban => {
            let ban_reason = signed("x8_sanctiontable_softban_by");
            let by = [("tag", asked.moderator.tag.as_str())];
            let unban_reason = format!(
                "{} | {}",
                asked.said("x8_sanctiontable_softban_unban", &[]),
                asked.said("x8_sanctiontable_moderator", &by)
            );
            softban(asked.db(), asked.order(), &ban_reason, &unban_reason)
                .await
                .map_err(|error| stopped_softban(asked, error))?
        }
        Action::Jail => {
            let action = [("action", tier.action.db_value())];
            let why = asked.said("x8_sanctiontable_unknown_type", &action);
            return Err(Stopped::Told(why));
        }
    };
    Ok(given)
}

/// What counts the offences of the member under this table.
async fn link_to_table(db: &ADb, given: &sanction::Model, table_id: &str) -> Result<(), DbErr> {
    sanction::Entity::update_many()
        .col_expr(
            sanction::Column::SanctionTableId,
            Expr::value(table_id.to_string()),
        )
        .filter(sanction::Column::Id.eq(given.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}
