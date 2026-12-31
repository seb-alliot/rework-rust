//! Who loses every role of the staff is reported on its server, which decides whether they
//! stay: nobody is kicked without two presses of a button.
// Bot: staffServerService.ts, `sendOffboardingAlert` and `handleStaffServerButton`.
use runique::prelude::*;
use twilight_model::{
    channel::message::component::{Component as Shown, TextDisplay},
    guild::Permissions,
    user::User,
};

use base_database::db::now;
use base_discord::{
    members::sanctions::kick,
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        post,
    },
    server_content::server,
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    messages::described::AsDescribed,
    module::Heard,
    screens::panels::WARNING,
    sending::calls::{ComponentCall, tag_of},
};
use entities_team::staff_server_link as link;
use guild_core::{
    language,
    staff_server::{Alert, channel_for},
};

use crate::following::name_of;

/// Then what is decided, the link and the member.
pub const BUTTON: &str = "staffserver:";

pub async fn tell(heard: &Heard, link: &link::Model, user: &User) {
    if let Err(failure) = post_alert(heard, link, user).await {
        let (link_id, user_id) = (&link.id, user.id.get());
        tracing::warn!(%failure, link_id, user_id, "départ du staff non signalé");
    }
}

async fn post_alert(heard: &Heard, link: &link::Model, user: &User) -> Result<(), Failed> {
    let db = &heard.engine.db;
    let (main_id, staff_id) = (link.main_guild_id.as_str(), link.staff_guild_id.as_str());
    let Some(channel_id) = channel_for(db, main_id, Alert::Offboarding).await? else {
        return Ok(());
    };
    let user_id = user.id.to_string();
    // Already gone from there: nothing is left to do.
    if server::ask_member(staff_id, &user_id).await?.is_none() {
        return Ok(());
    }
    let lang = language::spoken_on(db, staff_id).await;
    let (tag, guild) = (tag_of(user), name_of(main_id).await);
    let values = [("tag", &*tag), ("id", &user_id), ("guild", &guild)];
    let embed = Embed {
        title: said(lang, "x9_ss_offboard_title"),
        description: Some(said_with(lang, "x9_ss_offboard_desc", &values)),
        color: WARNING,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let buttons = Component::buttons(vec![
        button(
            Style::Danger,
            "kick",
            (&link.id, &user_id),
            said(lang, "x9_ss_btn_kick"),
        ),
        button(
            Style::Secondary,
            "keep",
            (&link.id, &user_id),
            said(lang, "x9_ss_btn_keep"),
        ),
    ]);
    post(
        &channel_id,
        &Message::embed(embed).with_components(vec![buttons]),
    )
    .await?;
    Ok(())
}

fn button(style: Style, deed: &str, (link_id, user_id): (&str, &str), label: String) -> Button {
    Button::new(style, format!("{BUTTON}{deed}:{link_id}:{user_id}"), label)
}

pub async fn use_button(call: &ComponentCall) -> Result<(), Failed> {
    let named = call.custom_id.strip_prefix(BUTTON).unwrap_or_default();
    let named: Vec<&str> = named.split(':').collect();
    let &[deed, link_id, user_id] = named.as_slice() else {
        return Ok(());
    };
    let link = link::Entity::find_by_id(link_id)
        .one(&call.engine.db)
        .await?;
    let Some(link) = link else {
        return refuse(call, "x9_ss_err_link_not_found").await;
    };
    let staff_id = link.staff_guild_id.as_str();
    if call.guild_id.as_deref() != Some(staff_id) {
        return refuse(call, "x9_ss_err_wrong_guild").await;
    }
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    let may_kick = permissions.is_some_and(|permissions| {
        permissions.intersects(Permissions::KICK_MEMBERS | Permissions::ADMINISTRATOR)
    });
    if !may_kick {
        return refuse(call, "x9_ss_err_no_perm").await;
    }

    call.update_later().await?;
    let tag = call.user_tag();
    let by = [("tag", tag.as_str())];
    let ending = match deed {
        "keep" => "x9_ss_footer_kept",
        "kick" => {
            ask_again(call, link_id, user_id).await;
            return Ok(());
        }
        "kickconfirm" => {
            let reason = said_with(call.lang, "x9_ss_kick_reason", &by);
            match kick(staff_id, user_id, &reason).await {
                Ok(()) => "x9_ss_footer_kicked",
                Err(error) => {
                    tracing::warn!(%error, user_id, staff_id, "membre non expulsé du serveur staff");
                    "x9_ss_footer_kick_failed"
                }
            }
        }
        _ => return Ok(()),
    };
    let ending = said_with(call.lang, ending, &by);
    call.take_buttons_away(|parts| sign(parts, &ending)).await;
    Ok(())
}

async fn refuse(call: &ComponentCall, why: &str) -> Result<(), Failed> {
    let refusal = Message::text(said(call.lang, why));
    call.answer_privately(&refusal).await
}

/// The buttons of the alert become those that confirm.
async fn ask_again(call: &ComponentCall, link_id: &str, user_id: &str) {
    let about = (link_id, user_id);
    let word = |key: &str| said(call.lang, key);
    let buttons = Component::buttons(vec![
        button(
            Style::Danger,
            "kickconfirm",
            about,
            word("x9_ss_btn_kick_confirm"),
        ),
        button(Style::Secondary, "keep", about, word("x9_ss_btn_cancel")),
    ]);
    let buttons: Option<Shown> = buttons.as_described();
    call.take_buttons_away(|parts| parts.extend(buttons)).await;
}

/// Writes at the foot of the alert what was decided.
fn sign(parts: &mut [Shown], ending: &str) {
    if let Some(Shown::Container(card)) = parts.first_mut() {
        card.components.push(Shown::TextDisplay(TextDisplay {
            content: format!("-# {ending}"),
            id: None,
        }));
    }
}
