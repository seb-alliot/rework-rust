//! What the staff is told of a verification: the link that didn't get to the member, and
//! the proof given.
use runique::{prelude::*, utils::aliases::ADb};

use super::{Fallback, FallbackKind, Parcel};
use crate::bot_texts::said;
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::server::{self, kind},
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::guild;
use entities_team::staff_member as staff;
use guild_core::{language, network::data_server};
use member_notifications::{
    kinds::VERIFICATION_UNDELIVERED,
    sending::{Notice, Severity, Ways, send_to_each},
};

const ORANGE: u32 = 0xff_a5_00;
const RED: u32 = 0xed_42_45;
const GREEN: u32 = 0x57_f2_87;
/// The grades told of what needs a decision.
const MANAGERS: [&str; 5] = [
    "Manager",
    "Admin",
    "Administrateur",
    "Fondateur",
    "Direction",
];
const DOUBLE_ACCOUNTS: &str = "/double-accounts";

pub(super) async fn tell_undelivered(
    db: &ADb,
    parcel: &Parcel<'_>,
    opened: Result<&Fallback, &str>,
) {
    let (lang, guild_id) = (parcel.lang, parcel.server.id());
    let user_id = parcel.user.id.as_str();
    let about = [("userId", user_id)];
    let place = match opened {
        Ok(fallback) => {
            let key = match fallback.kind {
                FallbackKind::Thread => "x8_verifdelivery_loc_thread",
                FallbackKind::Ticket => "x8_verifdelivery_loc_ticket",
            };
            said(lang, key, &[("channelId", &fallback.channel_id)])
        }
        Err(why) => format!("❌ {}", said(lang, why, &[])),
    };
    let mut description = said(lang, "x8_verifdelivery_failed_desc", &about);
    let (title, color) = if opened.is_ok() {
        ("x8_verifdelivery_failed_title_sent", ORANGE)
    } else {
        description.push_str(&said(lang, "x8_verifdelivery_failed_manual", &[]));
        ("x8_verifdelivery_failed_title_undelivered", RED)
    };
    let field = |key: &str| said(lang, key, &[]);
    let embed = Embed {
        title: field(title),
        color,
        description: Some(description),
        fields: vec![
            (
                field("x8_verifdelivery_field_member"),
                format!("{} (`{user_id}`)", parcel.user.tag),
                true,
            ),
            (
                field("x8_verifdelivery_field_reason"),
                parcel.reason.to_string(),
                false,
            ),
            (field("x8_verifdelivery_field_fallback"), place, false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    write_in_journal(db, guild_id, embed).await;

    let managers = match managers_of(db, guild_id).await {
        Ok(managers) => managers,
        Err(error) => {
            tracing::warn!(%error, guild_id, "staff non lu, lien non reçu non signalé");
            return;
        }
    };
    let (message, severity) = match opened {
        Ok(fallback) => (
            said(
                lang,
                "x8_verifdelivery_notify_delivered",
                &[("userId", user_id), ("channelId", &fallback.channel_id)],
            ),
            Severity::Warning,
        ),
        Err(_) => (
            said(lang, "x8_verifdelivery_notify_failed", &about),
            Severity::Error,
        ),
    };
    let title = field("x8_verifdelivery_notify_title");
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &VERIFICATION_UNDELIVERED,
        title: &title,
        message: &message,
        severity,
        link: Some(DOUBLE_ACCOUNTS),
        actor_id: None,
        data: None,
    };
    let managers = managers.iter().map(String::as_str);
    send_to_each(db, managers, &notice, || Ways {
        without_dm: true,
        ..Ways::default()
    })
    .await;
}

/// The staff members told of double accounts and of what goes with them.
pub async fn managers_of(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    staff::Entity::find()
        .select_only()
        .column(staff::Column::UserId)
        .filter(staff::Column::GuildId.eq(data_id))
        .filter(staff::Column::Grade.is_in(MANAGERS))
        .into_tuple()
        .all(db)
        .await
}

/// Says that the member proved who they are, `is_flagged` when they look like somebody
/// else's second account. `origin` is why they were asked.
pub async fn tell_completed(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    is_flagged: bool,
    origin: String,
) {
    let lang = language::chosen(db, guild_id).await;
    let (title, color, description, status) = if is_flagged {
        (
            "x8_verifdelivery_done_title_flagged",
            ORANGE,
            "x8_verifdelivery_done_desc_flagged",
            "x8_verifdelivery_status_flagged",
        )
    } else {
        (
            "x8_verifdelivery_done_title",
            GREEN,
            "x8_verifdelivery_done_desc",
            "x8_verifdelivery_status_verified",
        )
    };
    let field = |key: &str| said(lang, key, &[]);
    let embed = Embed {
        title: field(title),
        color,
        description: Some(said(lang, description, &[("userId", user_id)])),
        fields: vec![
            (
                field("x8_verifdelivery_field_member"),
                format!("<@{user_id}> (`{user_id}`)"),
                true,
            ),
            (field("x8_verifdelivery_field_origin"), origin, true),
            (field("x8_verifdelivery_field_status"), field(status), true),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    write_in_journal(db, guild_id, embed).await;
}

/// In the channel of the verifications, else in the journal of the server.
async fn write_in_journal(db: &ADb, guild_id: &str, embed: Embed) {
    let written = async {
        let places: Option<(Option<String>, Option<String>)> = guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::VerificationLogChannelId,
                guild::Column::LogChannelId,
            ])
            .into_tuple()
            .one(db)
            .await?;
        let (own, usual) = places.unwrap_or_default();
        let chosen = own
            .filter(|id| !id.is_empty())
            .or(usual.filter(|id| !id.is_empty()));
        let server = server::server(guild_id).await?;
        let channel = chosen.filter(|id| {
            let channel = (*server).as_ref().and_then(|server| server.channel(id));
            channel.is_some_and(|channel| channel.kind == kind::TEXT)
        });
        if let Some(channel_id) = channel {
            post(&channel_id, &Message::embed(embed)).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = written.await {
        tracing::warn!(?error, guild_id, "journal des vérifications non écrit");
    }
}
