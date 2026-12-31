//! The sanctions, the filters, the verification and the ban appeals.
use runique::prelude::serde_json::{Value, json};

use super::happened::Happened;
use crate::reading;
use discord_shared::language::said;
use guild_workflows::{graph::catalog::Family, values::number};

pub async fn sanction(it: &Happened<'_>) -> Option<Value> {
    it.payload["targetId"].as_str()?;
    let kind = it.text("type");
    // In seconds.
    let lasts = it.payload["duration"].as_f64().unwrap_or_default();
    Some(json!({
        "member": it.member_or_departed("targetId", "targetTag").await,
        "moderator": it.member("moderatorId").await,
        "typeLabel": it.label(Family::SanctionType, "type"),
        "reason": it.text("reason"),
        "minutes": number((lasts / 60.0).floor().max(0.0)),
        "isWarn": kind == "WARN",
        "isTimeout": kind == "TIMEOUT",
        "isKick": kind == "KICK",
        "isBan": kind == "BAN" || kind == "TEMP_BAN",
        "isSoftban": kind == "SOFTBAN",
        "type": kind,
    }))
}

pub async fn sanction_lifted(it: &Happened<'_>) -> Option<Value> {
    it.payload["targetId"].as_str()?;
    let kind = it.text("type");
    Some(json!({
        "member": it.member_or_departed("targetId", "targetTag").await,
        "typeLabel": it.label(Family::SanctionType, "type"),
        "isUnban": kind == "UNBAN",
        "isUntimeout": kind == "UNTIMEOUT",
        "type": kind,
    }))
}

pub async fn automod(it: &Happened<'_>) -> Option<Value> {
    Some(json!({
        "member": it.member("userId").await?,
        "channel": it.channel("channelId").await,
        "rule": it.text("rule"),
        "action": it.text("action"),
    }))
}

pub async fn aegis(it: &Happened<'_>) -> Option<Value> {
    let member = it.member("userId").await?;
    let category = it.text("category");
    let name = match category.as_str() {
        "TOXIC" => Some("y1_workflow_aegis_toxic"),
        "HARASSMENT" => Some("y1_workflow_aegis_harassment"),
        "CONFLICT" => Some("y1_workflow_aegis_conflict"),
        "DISTRESS" => Some("y1_workflow_aegis_distress"),
        _ => None,
    };
    let label = match name {
        Some(name) => said(reading::spoken(it.around).await, name),
        None => category.clone(),
    };
    Some(json!({
        "member": member,
        "channel": it.channel("channelId").await,
        "categoryLabel": label,
        "score": number(it.payload["score"].as_f64().unwrap_or_default()),
        "isToxic": category == "TOXIC",
        "isHarassment": category == "HARASSMENT",
        "isConflict": category == "CONFLICT",
        "isDistress": category == "DISTRESS",
        "isAutomatic": it.payload["status"] == "AUTO",
        "category": category,
    }))
}

pub async fn verified(it: &Happened<'_>) -> Option<Value> {
    let member = it.member("userId").await?;
    let is_captcha = it.payload["method"] == "CAPTCHA";
    let method = if is_captcha {
        "Captcha".to_string()
    } else {
        let lang = reading::spoken(it.around).await;
        said(lang, "y1_workflow_method_security_check")
    };
    Some(json!({
        "member": member,
        "methodLabel": method,
        "isCaptcha": is_captcha,
    }))
}

/// Who is banned isn't on the server any more.
pub async fn appeal_sent(it: &Happened<'_>) -> Value {
    json!({
        "member": it.member_or_departed("userId", "userTag").await,
        "sanctions": it.number("sanctionCount"),
    })
}

pub async fn appeal_decided(it: &Happened<'_>) -> Value {
    let decision = it.text("decision");
    let is_permanent = decision == "DENIED_PERMANENT";
    json!({
        "member": it.member_or_departed("userId", "userTag").await,
        "staff": it.member("staffId").await,
        "decisionLabel": it.label(Family::BanAppealDecision, "decision"),
        "reason": it.text("reason"),
        "isAccepted": decision == "ACCEPTED",
        "isDenied": decision == "DENIED" || is_permanent,
        "isPermanent": is_permanent,
    })
}
