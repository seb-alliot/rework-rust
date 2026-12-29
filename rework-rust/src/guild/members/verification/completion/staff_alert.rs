//! The staff told that a verification points to another account.
// Bot: securityVerificationService.ts, `notifyStaffOfDuplicate`.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::duplicates::{Duplicate, Method};
use base_database::db::now;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::format::iso_date;
use guild_core::language;
use guild_discord_logs::event_channel;
use guild_moderation::{asked_verifications::delivery::managers_of, bot_texts::said};
use member_notifications::{
    kinds::ACCOUNTS_DETECTED,
    sending::{Notice, Severity, Ways, send_to_each},
};

const GREEN: u32 = 0x57_f2_87;
const ORANGE: u32 = 0xff_a5_00;
const DOUBLE_ACCOUNTS: &str = "/double-accounts";

/// `channel` is the one the server chose for its verifications.
pub(super) async fn tell(
    db: &ADb,
    guild_id: &str,
    found: &Duplicate,
    is_linked: bool,
    channel: Option<&str>,
) {
    let lang = language::spoken_on(db, guild_id).await;
    // A link made is only told, a pending one waits for the staff: either can be silenced
    // alone.
    let event = if is_linked {
        "alt_detection"
    } else {
        "alt_validation"
    };
    event_channel::publish(db, guild_id, event, channel, alert(found, is_linked, lang)).await;

    let managers = managers_of(db, guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "staff non lu, double compte non signalé");
        Vec::new()
    });
    let (title, severity) = if is_linked {
        ("x8_secverif_notif_title_linked", Severity::Success)
    } else {
        ("x8_secverif_notif_title_potential", Severity::Warning)
    };
    let method = match found.method {
        Method::OtherAccount => "OAuth mismatch".to_string(),
        Method::SameDevice => said(lang, "x8_secverif_notif_device", &[]),
        Method::SameAddress => said(lang, "x8_secverif_notif_ip", &[]),
    };
    let about = [
        ("userId1", found.user_id.as_str()),
        ("userId2", found.other_id.as_str()),
        ("method", method.as_str()),
    ];
    let title = said(lang, title, &[]);
    let message = said(lang, "x8_secverif_notif_message", &about);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &ACCOUNTS_DETECTED,
        title: &title,
        message: &message,
        severity,
        link: Some(DOUBLE_ACCOUNTS),
        actor_id: None,
        data: None,
    };
    let managers = managers.iter().map(String::as_str);
    send_to_each(db, managers, &notice, || Ways {
        group_key: Some("security.alt_detected"),
        without_dm: true,
        ..Ways::default()
    })
    .await;
}

/// The alert, with the buttons the bot answers while the link waits.
fn alert(found: &Duplicate, is_linked: bool, lang: Lang) -> Message {
    let text = |key: &str| said(lang, &format!("x8_secverif_{key}"), &[]);
    let (user_id, other_id) = (&found.user_id, &found.other_id);
    let method = match found.method {
        Method::OtherAccount => "dup_oauth",
        Method::SameDevice => "dup_device",
        Method::SameAddress => "dup_ip",
    };
    let (title, status, color) = if is_linked {
        ("dup_title_linked", "dup_status_linked", GREEN)
    } else {
        ("dup_title_potential", "dup_status_pending", ORANGE)
    };
    let account = |id: &str| format!("<@{id}> (`{id}`)");
    let embed = Embed {
        title: text(title),
        color,
        description: Some(text("dup_desc")),
        fields: vec![
            (text("dup_account1"), account(user_id), true),
            (text("dup_account2"), account(other_id), true),
            (text("dup_method"), text(method), false),
            (text("dup_status"), text(status), false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let message = Message::embed(embed);
    if is_linked {
        return message;
    }
    let validates = Button::new(
        Style::Success,
        format!("secverif_validate:{user_id}:{other_id}"),
        text("btn_validate"),
    );
    let rejects = Button::new(
        Style::Secondary,
        format!("secverif_reject:{user_id}:{other_id}"),
        text("btn_reject"),
    );
    message.with_components(vec![Component::buttons(vec![
        validates.with_emoji("✅"),
        rejects.with_emoji("❌"),
    ])])
}
