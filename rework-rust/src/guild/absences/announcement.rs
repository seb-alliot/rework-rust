//! Who hears that an absence is declared: the channels of the section, the address the
//! server gave, the superior chosen, and those who lead the staff.
// Bot: staffLeadershipService.ts, `sendAbsenceDiscordRelay` and the end of `createAbsence`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::DerivePartialModel,
};

use super::{
    ABSENCES,
    shown_absence::{embed, length_of},
    shown_name,
};
use base_discord::{
    requests::{
        messages::{Embed, Mentions, Message, post},
        webhooks::{self, Appearance, WebhookKey},
    },
    server_content::channels::to_write_in,
};
use entities_settings::{
    dashboard_feature_config as settings, notification_target as target,
    notification_target::NotificationTargetType,
};
use entities_team::{staff_absence as absence, staff_member as staff};
use guild_core::{language, network::data_server_of};
use guild_outgoing_webhooks::post_plain;
use member_notifications::{
    kinds::{ABSENCE_PENDING, ABSENCE_REQUESTED, Severity},
    sending::{DmButton, Notice, Ways, send_or_log, send_to_each},
};

/// The grades told of every absence, by name.
const LEADING_GRADES: [&str; 5] = [
    "Manager",
    "Admin",
    "Administrateur",
    "Fondateur",
    "Direction",
];
/// Where the notifications lead.
const PLANNING: &str = "/planning";

/// An absence just written, with who it is about.
pub(super) struct Declared<'a> {
    pub guild_id: &'a str,
    pub absence: &'a absence::Model,
    pub away: &'a staff::Model,
    /// The owner of the server isn't always in the staff.
    pub superior: Option<&'a staff::Model>,
    pub superior_id: &'a str,
}

/// Where the section announces.
pub(super) struct Relay {
    /// `None` before the section was set.
    saved: Option<Saved>,
    more_channels: Vec<String>,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "settings::Entity")]
struct Saved {
    id: String,
    enabled: bool,
    channel_id: Option<String>,
    notification_role_id: Option<String>,
    notify_via_discord_channel: bool,
    notify_via_dm: bool,
    metadata: Option<Value>,
}

impl Relay {
    pub async fn of(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let saved = search!(settings::Entity => GuildId eq guild_id, FeatureKey eq ABSENCES)
            .into_select()
            .into_partial_model::<Saved>()
            .one(db)
            .await?;
        let more_channels = match &saved {
            Some(saved) => {
                search!(target::Entity =>
                    FeatureId eq saved.id.as_str(), Enabled eq true,
                    TargetType eq NotificationTargetType::DiscordChannel, TargetId not_null)
                .into_select()
                .select_only()
                .column(target::Column::TargetId)
                .into_tuple::<String>()
                .all(db)
                .await?
            }
            None => Vec::new(),
        };
        Ok(Self {
            saved,
            more_channels,
        })
    }

    fn metadata(&self, key: &str) -> Option<&Value> {
        self.saved.as_ref()?.metadata.as_ref()?.get(key)
    }

    /// Whether an absence waits for someone to accept it.
    pub fn needs_approval(&self) -> bool {
        self.metadata("requireApproval") == Some(&Value::Bool(true))
    }

    fn channels(&self) -> HashSet<&str> {
        let Some(saved) = self.saved.as_ref().filter(|s| s.notify_via_discord_channel) else {
            return HashSet::new();
        };
        let own = saved.channel_id.as_deref();
        let more = self.more_channels.iter().map(String::as_str);
        own.into_iter()
            .chain(more)
            .filter(|id| !id.is_empty())
            .collect()
    }

    /// Without a setting, by private message too.
    fn is_without_dm(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|saved| !saved.notify_via_dm)
    }
}

/// Announces the absence where the section says; what fails is only logged.
pub(super) async fn announce_in_channels(db: &ADb, relay: &Relay, declared: &Declared<'_>) {
    let Some(saved) = relay.saved.as_ref().filter(|saved| saved.enabled) else {
        return;
    };
    let channels = relay.channels();
    let address = relay.metadata("webhookUrl").and_then(Value::as_str);
    let address = address.filter(|address| address.starts_with("https://"));
    if channels.is_empty() && address.is_none() {
        return;
    }

    let lang = language::spoken_on(db, declared.guild_id).await;
    let embed = embed(declared, lang);
    let mut content = lang.get("bot.y6_staff_relay_content").into_owned();
    let mut mentions = Mentions::Closed;
    let role = saved.notification_role_id.as_deref();
    if let Some(role_id) = role.filter(|id| !id.is_empty()) {
        content = format!("{content} <@&{role_id}>");
        mentions = Mentions::of_role(role_id);
    }
    let message = Message {
        content: Some(content),
        embeds: vec![embed],
        mentions,
        ..Default::default()
    };
    for channel_id in channels {
        let posted = match to_write_in(declared.guild_id, channel_id).await {
            Ok(Some(_)) => post(channel_id, &message).await.map(|_| ()),
            Ok(None) => continue,
            Err(error) => Err(error),
        };
        if let Err(error) = posted {
            tracing::warn!(%error, channel_id, "absence non annoncée dans un salon");
        }
    }
    if let Some(address) = address
        && let Err(why) = post_at(address, &message).await
    {
        tracing::warn!(
            why,
            guild_id = declared.guild_id,
            "absence non envoyée au webhook"
        );
    }
}

/// To a webhook of Discord, or to any other service that takes the same shape.
async fn post_at(address: &str, message: &Message) -> Result<(), String> {
    if let Some(webhook) = WebhookKey::of_address(address) {
        let shown = Appearance {
            keeps_embeds: true,
            ..Default::default()
        };
        let sent = webhooks::send(&webhook, message, shown).await;
        return sent.map(|_| ()).map_err(|refusal| refusal.to_string());
    }
    let embeds: Vec<Value> = message.embeds.iter().map(Embed::written).collect();
    let body = json!({ "content": message.content, "embeds": embeds });
    post_plain(address, &body).await
}

/// Notifies the superior chosen, who accepts or refuses from the message when the server
/// asks for it, then those who lead the staff.
pub(super) async fn tell_colleagues(db: &ADb, relay: &Relay, declared: &Declared<'_>) {
    let (guild_id, absence) = (declared.guild_id, declared.absence);
    let lang = language::spoken_on(db, guild_id).await;
    let said = |key: &str| lang.get(&format!("bot.y6_staff_{key}")).into_owned();
    let summary = |key: &str| {
        said(key)
            .replace("{name}", shown_name(declared.away))
            .replace("{type}", &absence.kind)
            .replace("{duration}", &length_of(absence, lang))
            .replace("{reason}", &absence.reason)
    };
    let data = Some(json!({ "absenceId": absence.id }));
    let waits = relay.needs_approval();

    if relay.saved.as_ref().is_none_or(|saved| saved.enabled) {
        let title = said(if waits {
            "notif_to_approve"
        } else {
            "notif_pending"
        });
        let message = summary("notif_submitted_by");
        let notice = Notice {
            guild_id,
            user_id: declared.superior_id,
            kind: &ABSENCE_PENDING,
            title: &title,
            message: &message,
            severity: Severity::Warning,
            link: Some(PLANNING),
            actor_id: Some(&declared.away.user_id),
            data: data.clone(),
        };
        let button = |status: &str, label: &str, style| DmButton {
            custom_id: format!("absence:decide:{}:{status}", absence.id),
            label: said(label),
            style,
        };
        let ways = if waits {
            Ways {
                buttons: vec![
                    button("APPROVED", "absence_approve", "SUCCESS"),
                    button("REJECTED", "absence_reject", "DANGER"),
                ],
                ..Default::default()
            }
        } else {
            Ways {
                without_dm: relay.is_without_dm(),
                ..Default::default()
            }
        };
        send_or_log(db, notice, ways).await;
    }

    let staff_data_id = data_server_of(db, guild_id, staff::Entity).await;
    let leaders = search!(staff::Entity =>
        GuildId eq staff_data_id, Grade in (LEADING_GRADES))
    .filter(staff::Column::UserId.ne(declared.superior_id))
    .into_select()
    .select_only()
    .column(staff::Column::UserId)
    .into_tuple::<String>()
    .all(db)
    .await;
    let leaders = match leaders {
        Ok(leaders) => leaders,
        Err(error) => {
            tracing::warn!(%error, guild_id, "responsables du staff non prévenus d'une absence");
            return;
        }
    };
    let (title, message) = (said("notif_requested"), summary("notif_submitted"));
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &ABSENCE_REQUESTED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some(PLANNING),
        actor_id: Some(&declared.away.user_id),
        data,
    };
    let ways = || Ways {
        group_key: Some(ABSENCE_REQUESTED.name),
        without_dm: relay.is_without_dm(),
        ..Default::default()
    };
    send_to_each(db, leaders.iter().map(String::as_str), &notice, ways).await;
}
