//! The report of a sanction: opened with what is known, for its moderator to complete,
//! or written alone when the server asks for none.
// Bot: sanctionService.ts, `emitSanctionReportReminder`.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{self, json},
        *,
    },
};

use super::super::Order;
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use entities_sanctions::{sanction, sanction_report as report};
use entities_servers::{guild, guild_regulation_article as article, member_profile as profile};
use entities_settings::dashboard_audit_log as log;
use guild_core::{language, network::data_server, public_page};
use member_notifications::{
    kinds::SANCTION_REPORT_REQUIRED,
    sending::{Notice, Severity, Ways, send_or_log},
};

pub(crate) async fn open(
    db: &ADb,
    sanction_data_id: &str,
    order: Order<'_>,
    given: &sanction::Model,
) {
    let opened = async {
        let data_id = data_server(db, order.guild_id).await;
        let (wanted, skips_bots) = asked_for(db, order.guild_id).await?;
        if skips_bots && is_bot(db, &data_id, &given.target_user_id).await? {
            return Ok(());
        }
        let rules = if wanted {
            broken_rules(db, &data_id, order.reason).await?
        } else {
            "[]".to_string()
        };
        write(db, sanction_data_id, order, given, rules, wanted).await?;
        if wanted {
            ask_for(db, order, given).await?;
        }
        Ok::<_, DbErr>(())
    };
    if let Err(error) = opened.await {
        tracing::warn!(%error, sanction = given.id, "rapport de sanction non préparé");
    }
}

/// Whether the server wants its reports filled in, and whether bots are left out.
pub(crate) async fn asked_for(db: &ADb, guild_id: &str) -> Result<(bool, bool), DbErr> {
    let setting = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::SanctionReportEnabled,
            guild::Column::SanctionReportSkipBots,
        ])
        .into_tuple::<(bool, bool)>()
        .one(db);
    let runs = public_page::runs(db, guild_id, "sanctions");
    let (setting, runs) = tokio::try_join!(setting, runs)?;
    let (enabled, skips_bots) = setting.unwrap_or_default();
    Ok((enabled && runs, skips_bots))
}

pub(crate) async fn is_bot(db: &ADb, data_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let is_bot = search!(profile::Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(profile::Column::IsBot)
        .into_tuple::<bool>()
        .one(db)
        .await?;
    Ok(is_bot.unwrap_or(false))
}

/// The article of the rules the reason names, or the reason itself in its place.
async fn broken_rules(db: &ADb, data_id: &str, reason: &str) -> Result<String, DbErr> {
    let articles: Vec<(String, String, String)> = search!(article::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([
            article::Column::Id,
            article::Column::Title,
            article::Column::Description,
        ])
        .into_tuple()
        .all(db)
        .await?;
    let said = reason.to_lowercase();
    let named = articles
        .iter()
        .find(|(_, title, _)| str::contains(&said, title.to_lowercase().as_str()));
    let rule = match named {
        Some((id, title, description)) => {
            let description = if description.is_empty() {
                title
            } else {
                description
            };
            json!({ "id": id, "title": title, "description": description })
        }
        None => {
            let description = match reason {
                "" => "Sanction appliquée via la commande",
                reason => reason,
            };
            json!({ "id": "auto_command", "title": "Infraction", "description": description })
        }
    };
    serde_json::to_string(&[rule]).map_err(|error| DbErr::Json(error.to_string()))
}

async fn write(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    given: &sanction::Model,
    broken_rules: String,
    is_to_complete: bool,
) -> Result<(), DbErr> {
    let named = |tag: &str, unnamed: &str, id: &str| match tag.trim() {
        "" => format!("{unnamed} {id}"),
        tag => tag.to_string(),
    };
    let detailed_reason = match (order.reason, is_to_complete) {
        ("", true) => "Rapport pré-rempli via la commande.",
        ("", false) => "Rapport créé automatiquement (rapports manuels désactivés).",
        (reason, _) => reason,
    };
    let Ok(kind) = given.kind.db_value().parse::<report::SanctionType>() else {
        return Ok(());
    };
    let (moderator, target) = (order.moderator, order.target);
    report::ActiveModel {
        guild_id: Set(data_id.to_string()),
        sanction_id: Set(Some(given.id.clone())),
        staff_pseudo: Set(named(&moderator.tag, "Modérateur", &moderator.id)),
        incident_at: Set(now()),
        member_pseudo: Set(named(&target.tag, "Utilisateur", &target.id)),
        member_reference: Set(target.id.clone()),
        sanction_type: Set(kind),
        sanction_duration_label: Set(given.duration_seconds.and_then(duration_label)),
        broken_rules: Set(broken_rules),
        detailed_reason: Set(detailed_reason.to_string()),
        evidence_links: Set(Some(order.evidence_links.to_vec())),
        created_by_user_id: Set(moderator.id.clone()),
        created_by_tag: Set(Some(moderator.tag.clone())),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Tells the moderator the report waits for them, in the journal too.
async fn ask_for(db: &ADb, order: Order<'_>, given: &sanction::Model) -> Result<(), DbErr> {
    let kind = given.kind.db_value();
    let (guild_id, target) = (order.guild_id, order.target.tag.as_str());
    let moderator = order.moderator;
    log::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user: Set(moderator.tag.clone()),
        action: Set("Rapport de sanction requis".to_string()),
        context: Set(format!("Sanction {kind}")),
        module: Set("Sanctions".to_string()),
        event_type: Set("Action requise".to_string()),
        details: Set(format!(
            "Sanction {kind} appliquée à {target}. Rapport à compléter pour {}. ID sanction: {}.",
            moderator.tag, given.id
        )),
        ..Default::default()
    }
    .insert(db)
    .await?;
    tell_pages(guild_id, live_updates::SANCTIONS);

    let lang = language::chosen(db, guild_id).await;
    let named = match target {
        "" => order.target.id.as_str(),
        tag => tag,
    };
    let message = lang
        .get("bot.y5_sanctionService_report_required_body")
        .replace("{target}", named);
    let link = format!("/security/sanctions?sanction={}", given.id);
    let notice = Notice {
        guild_id,
        user_id: &moderator.id,
        kind: &SANCTION_REPORT_REQUIRED,
        title: &lang.get("bot.y5_sanctionService_report_required_title"),
        message: &message,
        severity: Severity::Warning,
        link: Some(&link),
        actor_id: None,
        data: Some(json!({ "sanctionId": given.id })),
    };
    send_or_log(db, notice, Ways::default()).await;
    Ok(())
}

/// How long a sanction lasts, as a report writes it: `2j 3h`.
pub fn duration_label(seconds: i32) -> Option<String> {
    if seconds <= 0 {
        return None;
    }
    let parts = [
        (seconds / 86_400, "j"),
        (seconds % 86_400 / 3600, "h"),
        (seconds % 3600 / 60, "m"),
    ];
    let shown: Vec<String> = parts
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, unit)| format!("{count}{unit}"))
        .collect();
    Some(if shown.is_empty() {
        format!("{seconds}s")
    } else {
        shown.join(" ")
    })
}
