//! `/widget`: the card of the staff on one's own Discord profile.
//!
//! The cards of a whole server are put again by the task `widget-refresh`, of the staff
//! directory.
use runique::{prelude::*, translation::with_lang};

use base_database::{
    data_server::data_server_of,
    db::{create_or_change, now},
};
use base_discord::{
    Refusal,
    requests::messages::{Message, components::Component},
    server_content::{emojis::Emojis, server},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::public_address::api_url;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        account_picture::AccountPicture,
        panels::{DARK, Panel, SUCCESS, refusal},
    },
    sending::calls::CommandCall,
};
use entities_settings::widget_subscription::{ActiveModel, Column, Entity, Model};
use entities_team::staff_member;
use guild_preferences::widget::pushing;

const WARNING: u32 = 0xfee75c;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let texts = Texts {
        call,
        emojis: Emojis::of_discord().await,
    };
    let message = match (call.guild_id.as_deref(), call.path().as_slice()) {
        (None, _) => texts.refusal("guild_only", ""),
        (Some(guild_id), ["activer"]) => turn_on(&texts, guild_id).await?,
        (Some(guild_id), ["desactiver"]) => turn_off(&texts, guild_id).await?,
        (Some(guild_id), ["refresh"]) => refresh(&texts, guild_id).await?,
        (Some(guild_id), ["info"]) => info(&texts, guild_id).await?,
        _ => return Ok(()),
    };
    call.edit_answer(&message).await
}

struct Texts<'a> {
    call: &'a CommandCall,
    emojis: Emojis,
}

impl Texts<'_> {
    fn said(&self, name: &str) -> String {
        said(self.call.lang, &format!("x1_widget_{name}"))
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("x1_widget_{name}"), values)
    }

    /// The text `title`, then `reason` when there is one.
    fn refusal(&self, title: &str, reason: &str) -> Message {
        refusal(&self.emojis, &self.said(title), reason)
    }

    fn done(&self, title: &str, body: &str) -> Message {
        let (title, body) = (self.said(title), self.said(body));
        let text = format!("{} **{title}**\n{body}", self.emojis.draw(":success:"));
        let parts = vec![Component::text(text)];
        Message::components(vec![Component::container(Some(SUCCESS), parts)])
    }

    fn panel(
        &self,
        color: u32,
        title: String,
        picture: Option<String>,
        parts: Vec<Component>,
    ) -> Message {
        let panel = Panel {
            color,
            title,
            picture,
            parts,
            footer: self.said("footer"),
        };
        panel.drawn(&self.emojis)
    }
}

/// Where a member lets Kotbo write on their profile.
fn sign_in_url() -> String {
    format!(
        "{}/api/auth/discord/widget-login?returnTo=/widget",
        api_url()
    )
}

async fn turn_on(texts: &Texts<'_>, guild_id: &str) -> Result<Message, Failed> {
    let (engine, user_id) = (&texts.call.engine, texts.call.user_id.as_str());
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff = search!(staff_member::Entity => GuildId eq data_id, UserId eq user_id);
    if staff.count(db).await? == 0 {
        let reason = texts.said("staff_required");
        return Ok(texts.refusal("denied_title", &reason));
    }
    let subscription = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        enabled: Set(true),
        ..Default::default()
    };
    create_or_change(db, subscription, &[Column::GuildId, Column::UserId]).await?;
    let pushed = with_lang(texts.call.lang, pushing::push(db, guild_id, user_id)).await;
    forget_server_at_once(engine, guild_id).await;

    let url = sign_in_url();
    let Err(error) = pushed else {
        let title = texts.said("enabled_title");
        let title = format!("{} {title}", texts.emojis.draw(":success:"));
        let body = Component::text(texts.said_with("enabled_body", &[("url", &url)]));
        return Ok(texts.panel(SUCCESS, title, None, vec![body]));
    };
    let title = texts.said("sync_failed_title");
    let title = format!("{} {title}", texts.emojis.draw(":warning:"));
    let (arrow, dot) = (texts.emojis.draw(":arrow:"), texts.emojis.draw(":dot:"));
    let body = texts.said_with(
        "sync_failed_body",
        &[("arrow", &arrow), ("dot", &dot), ("url", &url)],
    );
    let why = texts.said_with("error_label", &[("error", &error)]);
    let parts = vec![
        Component::text(body),
        Component::separator(true),
        Component::text(format!("{} {why}", texts.emojis.draw(":error:"))),
    ];
    Ok(texts.panel(WARNING, title, None, parts))
}

async fn turn_off(texts: &Texts<'_>, guild_id: &str) -> Result<Message, Failed> {
    let (engine, user_id) = (&texts.call.engine, texts.call.user_id.as_str());
    Entity::update_many()
        .set(ActiveModel {
            enabled: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .exec(&engine.db)
        .await?;
    let taken_off = with_lang(texts.call.lang, pushing::take_off(&engine.db, user_id)).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(match taken_off? {
        Ok(()) => texts.done("disabled_title", "disabled_body"),
        Err(error) => {
            let reason = texts.said_with("partial_body", &[("error", &error)]);
            texts.refusal("partial_title", &reason)
        }
    })
}

async fn refresh(texts: &Texts<'_>, guild_id: &str) -> Result<Message, Failed> {
    let (db, user_id) = (&texts.call.engine.db, texts.call.user_id.as_str());
    let subscription = subscription(db, guild_id, user_id).await?;
    if !subscription.is_some_and(|subscription| subscription.enabled) {
        let reason = texts.said("none_body");
        return Ok(texts.refusal("none_title", &reason));
    }
    let pushed = with_lang(texts.call.lang, pushing::push(db, guild_id, user_id)).await;
    Ok(match pushed {
        Ok(()) => texts.done("refreshed_title", "refreshed_body"),
        Err(error) => texts.refusal("refresh_fail", &format!("`{error}`")),
    })
}

async fn info(texts: &Texts<'_>, guild_id: &str) -> Result<Message, Failed> {
    let call = texts.call;
    let subscription = subscription(&call.engine.db, guild_id, &call.user_id).await?;
    let is_on = subscription.as_ref().is_some_and(|row| row.enabled);
    let since = subscription.map_or_else(
        || "-".to_string(),
        |row| row.created_at.format("%d/%m/%Y").to_string(),
    );
    let known = server::server(guild_id).await.map_err(Refusal::from)?;
    let name = (*known)
        .as_ref()
        .map_or(guild_id, |server| server.name.as_str());
    let (color, icon, state) = if is_on {
        (SUCCESS, ":online:", "active")
    } else {
        (DARK, ":offline:", "inactive")
    };
    let state = format!("{} {}", texts.emojis.draw(icon), texts.said(state));

    let arrow = texts.emojis.draw(":arrow:");
    let lines = [
        ("status", state.as_str()),
        ("server", name),
        ("since", since.as_str()),
    ]
    .map(|(line, value)| format!("{arrow} {}", texts.said_with(line, &[("value", value)])));
    let authorize = texts.said_with("authorize", &[("url", &sign_in_url())]);
    let title = texts.said("info_title");
    let title = format!("{} {title}", texts.emojis.draw(":profile:"));
    let parts = vec![
        Component::separator(true),
        Component::text(lines.join("\n")),
        Component::separator(true),
        Component::text(format!("{} {authorize}", texts.emojis.draw(":link:"))),
    ];
    Ok(texts.panel(color, title, Some(call.user.picture()), parts))
}

async fn subscription(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => GuildId eq guild_id, UserId eq user_id)
        .first(db)
        .await
}
