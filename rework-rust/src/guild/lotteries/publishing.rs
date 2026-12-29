//! `POST /lotteries/{lottery_id}/publish`: a draft is announced, and its tickets sold.
use runique::chrono::TimeDelta;
use runique::translation::t;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::{
    LotteryInPath, announcement, conflict,
    drafts::{bad_request, find_lottery, record_write},
    formulaires::SOONEST,
    refused,
    stored::{self, Prize},
};
use base_database::db::now;
use base_discord::{requests::messages, rights::reach::BotReach};
use base_web::response::Failure;
use entities_games::lottery::{ActiveModel, Column, Entity, Model};
use guild_core::{access::Own, provisioning::to_the_end};

/// Refuses a prize the bot can't give: the role may have moved above its own since the
/// draft was saved.
async fn check_roles(guild_id: &str, lottery: &Model) -> Result<(), Failure> {
    let prizes = stored::prizes(&lottery.prizes);
    let roles = prizes.iter().filter_map(|prize| match prize {
        Prize::Role { role_id } => Some(*role_id),
        _ => None,
    });
    let roles: Vec<&str> = roles.collect();
    if roles.is_empty() {
        return Ok(());
    }
    let reach = BotReach::with_roles(guild_id, &roles).await?;
    if roles.iter().all(|role_id| reach.may_give(role_id)) {
        return Ok(());
    }
    let why = "Le bot ne peut pas donner un des rôles choisis.";
    Err(bad_request("lot_bad_role", why))
}

/// What the draft still lacks.
fn check_complete(lottery: &Model) -> Result<(), Failure> {
    let lacks = |code: &str, text: &str| Err(refused(code, &t(text)));
    if lottery.channel_id.is_none() {
        return lacks("lot_no_channel", "dashboard.lot_blocker_no_channel");
    }
    if stored::offers(&lottery.offers).is_empty() {
        return lacks("lot_no_offer", "dashboard.lot_blocker_no_offer");
    }
    if stored::prizes(&lottery.prizes).is_empty() {
        return lacks("lot_no_prize", "dashboard.lot_blocker_no_prize");
    }
    if lottery.ends_at - now() < TimeDelta::minutes(SOONEST) {
        let why = t("dashboard.lot_error_end_too_soon").replace("{min}", &SOONEST.to_string());
        return Err(refused("lot_end_too_soon", &why));
    }
    Ok(())
}

/// Announces the draft, then opens it. Of two clicks, the second takes its own message
/// away.
async fn open(db: &ADb, lottery: &Model) -> Result<(), Failure> {
    if lottery.status != "DRAFT" {
        return Err(conflict("lot_not_draft"));
    }
    check_complete(lottery)?;
    let channel = announcement::channel_of(lottery).await;
    let channel = channel.ok_or_else(|| conflict("lot_channel_unavailable"))?;
    let message = announcement::message_of(db, lottery).await?;
    let message_id = match messages::post(&channel.id, &message).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::warn!(%error, lottery = %lottery.id, "loterie non publiée");
            return Err(conflict("lot_channel_unavailable"));
        }
    };

    let opened = Entity::update_many()
        .set(ActiveModel {
            status: Set("OPEN".to_string()),
            message_id: Set(Some(message_id.clone())),
            opened_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(lottery.id.as_str()))
        .filter(Column::Status.eq("DRAFT"))
        .exec(db)
        .await;
    if !matches!(&opened, Ok(opened) if opened.rows_affected > 0) {
        if let Err(error) = messages::remove(&channel.id, &message_id, "").await {
            tracing::warn!(%error, message_id, "annonce de loterie en trop non supprimée");
        }
        opened?;
        return Err(conflict("lot_not_draft"));
    }
    announcement::planned_event::follow_aside(db, &lottery.id);
    Ok(())
}

pub async fn publish(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    let (_, lottery) = find_lottery(&engine.db, &member, &lottery_id).await?;
    check_roles(&member.guild_id, &lottery).await?;
    to_the_end(async move {
        open(&engine.db, &lottery).await?;
        let channel_id = lottery.channel_id.as_deref().unwrap_or_default();
        let details = format!("« {} » dans le salon {channel_id}", lottery.title);
        record_write(&engine, &member, "Publication d'une loterie", &details).await;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
