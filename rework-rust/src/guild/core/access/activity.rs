//! What the dashboard keeps of those who come to it.
use runique::{axum::http, prelude::*, utils::aliases::ADb};

use super::InGuild;
use crate::network::data_server;
use base::{
    common::{
        database::db::{now, read_column},
        scheduling::background::run_in_background,
    },
    discord::server_content::server,
};
use entities_kotbo_admin::admin_audit_log;
use entities_servers::{guild, member_profile};

/// Opening a dashboard is a sign of life from a member who never writes. Kept
/// unless the server refuses the statistics.
pub fn visited(db: ADb, member: &InGuild) {
    let (guild_id, user_id) = (member.guild_id.clone(), member.session.user_id.clone());
    run_in_background("visite du dashboard", async move {
        let allowed = read_column::<guild::Entity, bool>(
            &db,
            guild::Column::AnalyticsEnabled,
            (guild::Column::Id, &guild_id),
        )
        .await?;
        if allowed == Some(true) {
            let data_id = data_server(&db, &guild_id).await;
            member_profile::Entity::update_many()
                .set(member_profile::ActiveModel {
                    last_dashboard_login_at: Set(Some(now())),
                    ..Default::default()
                })
                .filter(member_profile::Column::GuildId.eq(data_id))
                .filter(member_profile::Column::UserId.eq(user_id))
                .exec(&db)
                .await?;
        }
        Ok::<_, DbErr>(())
    });
}

/// Logs the write of a bot administrator on a server that isn't theirs.
pub fn record_admin_write(db: ADb, member: &InGuild, parts: &http::request::Parts) {
    let (method, route) = (parts.method.as_str(), parts.uri.path());
    let guild_id = member.guild_id.clone();
    let log = admin_audit_log::ActiveModel {
        actor_id: Set(member.session.user_id.clone()),
        actor_name: Set(Some(member.session.username.clone())),
        action: Set("dashboard.global_admin_write".to_string()),
        target_type: Set(Some("guild".to_string())),
        target_id: Set(Some(guild_id.clone())),
        metadata: Set(Some(
            serde_json::json!({ "method": method, "route": route }),
        )),
        ip: Set(parts
            .extensions
            .get::<ClientIp>()
            .map(|ClientIp(ip)| ip.to_string())),
        ..Default::default()
    };
    let what = format!("{method} {route}");
    run_in_background("journal admin", async move {
        let server = server::server(&guild_id).await.ok();
        let name = server
            .as_deref()
            .and_then(Option::as_ref)
            .map_or(guild_id.as_str(), |server| server.name.as_str());
        let summary: String = format!("{what} sur {name}").chars().take(500).collect();
        admin_audit_log::ActiveModel {
            summary: Set(summary),
            ..log
        }
        .insert(&db)
        .await
    });
}
