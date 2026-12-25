//! The state of a server: all the dashboard needs to open it. What it lists of the
//! moderation and the staff is read by who asks for it (`guild_full_state`), so that
//! the frame of the pages, which shows none of it, doesn't depend on them.
mod catalog;
mod discord;
mod settings;
mod trends;

pub use self::settings::runtime;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    common::writing::format::iso_date,
    discord::{DiscordError, server_content::server},
    settings::SETTINGS,
};
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::{self, rights},
    journal,
    modules::plan,
    network::data_server,
};

/// What the state lists of the other modules, as the dashboard reads it.
#[derive(Default)]
pub struct ModuleLists {
    pub sanctions: Vec<Value>,
    pub reports: Vec<Value>,
    pub regulation: Vec<Value>,
    pub sanction_tables: Vec<Value>,
    pub staff_roles: Vec<String>,
}

/// The state the home page needs, without its lists, for the pages in Tera.
pub async fn overview(db: &ADb, member: &InGuild) -> Result<Option<Value>, DbErr> {
    Box::pin(build(db, member, true, |_, _| async {
        Ok::<_, DbErr>(ModuleLists::default())
    }))
    .await
}

/// `None` for a server the database doesn't know. `read_lists` reads what the state
/// lists of the other modules, from the server and from the id its data are under.
pub async fn build<Reading>(
    db: &ADb,
    member: &InGuild,
    overview: bool,
    read_lists: impl FnOnce(guild::Model, String) -> Reading,
) -> Result<Option<Value>, DbErr>
where
    Reading: Future<Output = Result<ModuleLists, DbErr>>,
{
    let (id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let access = member.access;
    let Some(guild) = guild::Entity::find_by_id(id.to_string()).one(db).await? else {
        return Ok(None);
    };

    let (stored, running) = features::of_server(db, &guild).await?;
    let plan = plan::plan_of(&guild);

    // Without Discord, the page still opens with what the database holds.
    let (server, me) = tokio::join!(server::server(id), server::member(id, user_id));
    let server = server.map_err(warn).ok();
    let me = me.map_err(warn).ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let me = me
        .as_deref()
        .and_then(Option::as_ref)
        .filter(|_| server.is_some());

    let mut rights = rights::of_member(db, id, access, user_id, server, me, &stored).await?;
    rights.insert(
        "ticket_reviews".to_string(),
        rights::ticket_reviews(
            guild.ticket_satisfaction_log_channel_id.as_deref(),
            server,
            me,
        ),
    );

    let full = !overview;
    let days = trends::last_days();
    let data_id = data_server(db, id).await;
    let (runtime, audit, lists, stats, own) = tokio::try_join!(
        settings::runtime(db, id),
        journal::latest(db, id, overview),
        read_lists(guild.clone(), data_id),
        trends::stats(db, id, &days),
        settings::own_settings(db, id),
    )?;
    let ModuleLists {
        sanctions,
        reports,
        regulation,
        sanction_tables,
        staff_roles,
    } = lists;

    // Each page reads its part of the state, sent whole: a section closed to
    // the member must not be in it at all.
    let may_read =
        |key: &str| access.can_manage_settings() || rights.get(key).is_none_or(|r| r.can_view);
    let interactions = |key: &str| match key {
        "sanctions" => sanctions.len(),
        "activity" => audit.len(),
        _ => 0,
    };
    let audit_shown: Vec<&Value> = audit
        .iter()
        .filter(|entry| may_read(journal::section_of(entry)))
        .collect();
    let automations = sanctions.len() + audit.len();
    let analytics = trends::analytics(&days, &stats, automations, may_read("analytics"));
    let modules = catalog::modules_of(&guild, plan, &running, interactions);
    let moderation = if may_read("sanctions") {
        json!({ "sanctions": sanctions, "sanctionReports": reports, "sanctionTables": sanction_tables })
    } else {
        json!({ "sanctions": [], "sanctionReports": [], "sanctionTables": [] })
    };

    let mut state = own;
    for part in [
        settings::channels_of(&guild),
        settings::switches(&guild, &running),
        settings::preferences(&guild, &runtime),
        discord::lists(server.filter(|_| full)),
        moderation,
        json!({
            "guildName": server
                .map_or_else(|| format!("Serveur {id}"), |server| server.name.clone()),
            "plan": plan,
            "trialEndsAt": guild.stripe_current_period_end.as_ref()
                .filter(|_| guild.stripe_subscription_status.as_deref() == Some("trialing"))
                .map(iso_date),
            "onboardingRequired": SETTINGS.onboarding && guild.onboarding_completed_at.is_none(),
            "onboardingCanFinishWithoutPayment":
                !SETTINGS.sells_plans || plan::is_served(&guild),
            "modules": modules,
            "moduleStates": running,
            "staffRoleIds": staff_roles,
            // The bot alone knows its commands: they come with their own block.
            "commandCatalog": [],
            "access": {
                "level": access.level(),
                "canModerateContent": access.can_moderate(),
                "canManageSettings": access.can_manage_settings(),
            },
            "featureAccess": rights,
            "auditTrail": audit_shown,
            "regulationRules": regulation,
            "analytics": analytics,
            "member": server.zip(me).map(|(server, me)| discord::member(server, me)),
        }),
    ] {
        if let Value::Object(part) = part {
            state.extend(part);
        }
    }
    Ok(Some(state.into()))
}

fn warn(error: DiscordError) {
    tracing::warn!(%error, "serveur Discord illisible");
}
