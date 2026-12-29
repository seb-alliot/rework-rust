//! What the dashboard makes on Discord for the birthdays: the announcement being
//! written, tried on who asks (`POST /birthdays/test`), the message under which the
//! members write their date (`POST /birthdays/panel`) and the role of the day
//! (`POST /birthdays/role`).
use runique::sea_orm::ActiveValue;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{Lang, t, tf},
};

use super::{BIRTHDAYS, role_manageable, settings as shown};
use crate::settings_changes::{ChangedSettings, changes_in};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_discord::{
    requests::messages::{
        self, Embed, Mentions, Message,
        components::{Button, Component, Style},
    },
    rights::{bot_rights, permissions::MANAGE_ROLES, reach::BotReach},
    server_content::{
        channels,
        role_changes::{self, RoleSettings},
        server::{self, Member, Server},
    },
};
use base_web::{limits::rate_limiter, request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_community_life::birthday_config as config;
use guild_core::{
    access::InGuild,
    features::sections::Sections,
    journal, language, placeholders,
    provisioning::{Pause, UnderWay},
};

/// The button under the message where the members write their date: the bot answers it.
const PANEL_BUTTON: &str = "bday:panel";
const LONGEST_PANEL: usize = 1000;
/// Of an announcement without a color of its own, as the bot draws it.
const USUAL_COLOR: u32 = 0x5865f2;
const ROLE_COLOR: u32 = 0xf47fff;

/// None of them may flood a channel.
static TRIES: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(2, 60));
static PANELS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(3, 60));

/// A refusal with the text `api.{code}`, and the code for the page to say it its own way.
fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::refused_with(status, &t(&format!("api.{code}")), Some(code))
}

/// The same with what its text holds, named in `params` for the page.
fn refused_with(status: StatusCode, code: &str, held: &[&str], params: Value) -> Failure {
    let why = tf(&format!("api.{code}"), held);
    Failure::Refused(
        status,
        json!({ "error": why, "code": code, "params": params }),
    )
}

fn limited(limiter: &RateLimiter, guild_id: &str) -> Result<(), Failure> {
    if limiter.is_allowed(guild_id) {
        Ok(())
    } else {
        Err(refused(StatusCode::TOO_MANY_REQUESTS, "bday_rate_limited"))
    }
}

/// `POST /birthdays/test`: the settings sent, saved or not, celebrate who asks.
pub async fn try_announcement(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    limited(&TRIES, guild_id)?;
    let changes = match sent.as_object() {
        Some(fields) if !fields.is_empty() => changes_in(&sent)?,
        _ => <config::ActiveModel as Default>::default(),
    };
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;

    let known = server::server(guild_id).await?;
    let Some(server) = (*known).as_ref() else {
        return Err(refused(StatusCode::NOT_FOUND, "bday_guild_not_found"));
    };
    let written = Written::of(&changes, saved.as_ref());
    let Some(channel_id) = written.channel_id else {
        return Err(refused(StatusCode::BAD_REQUEST, "bday_channel_required"));
    };
    let Some(channel) = channels::to_write_in(guild_id, channel_id).await? else {
        return Err(refused(StatusCode::BAD_REQUEST, "bday_channel_unavailable"));
    };
    let celebrated = server::member(guild_id, &member.session.user_id).await?;
    let Some(celebrated) = (*celebrated).as_ref() else {
        return Err(refused(StatusCode::BAD_REQUEST, "bday_not_member"));
    };

    let lang = language::spoken_on(db, guild_id).await;
    let announcement = written.announcement(server, celebrated, lang);
    messages::post(&channel.id, &announcement).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What an announcement is made of: the settings being written, else those saved.
struct Written<'a> {
    channel_id: Option<&'a str>,
    messages: Vec<&'a str>,
    has_embed: bool,
    color: Option<&'a str>,
    image_url: Option<&'a str>,
}

impl<'a> Written<'a> {
    fn of(sent: &'a config::ActiveModel, saved: Option<&'a config::Model>) -> Self {
        let text = |sent: &'a ActiveValue<Option<String>>,
                    saved: Option<&'a Option<String>>|
         -> Option<&'a str> { sent.try_as_ref().or(saved)?.as_deref() };
        let filled = |text: &&str| !text.is_empty();
        let others = sent
            .extra_messages
            .try_as_ref()
            .or(saved.map(|saved| &saved.extra_messages))
            .and_then(|others| others.as_deref())
            .unwrap_or_default();
        let first = text(&sent.message, saved.map(|saved| &saved.message));
        let messages = first.into_iter().chain(others.iter().map(String::as_str));
        Self {
            channel_id: text(&sent.channel_id, saved.map(|saved| &saved.channel_id)).filter(filled),
            messages: messages.filter(|text| !text.trim().is_empty()).collect(),
            has_embed: sent
                .embed_enabled
                .try_as_ref()
                .copied()
                .unwrap_or_else(|| saved.is_some_and(|saved| saved.embed_enabled)),
            color: text(&sent.embed_color, saved.map(|saved| &saved.embed_color)).filter(filled),
            image_url: text(&sent.image_url, saved.map(|saved| &saved.image_url)).filter(filled),
        }
    }

    /// The announcement for `celebrated` alone, without its buttons: nobody answers a try.
    fn announcement(&self, server: &Server, celebrated: &Member, lang: Lang) -> Message {
        let mention = format!("<@{}>", celebrated.id());
        let text = match drawn(&self.messages) {
            Some(template) => placeholders::filled(template, server, Some(celebrated)),
            None => lang
                .get("bot.bday_announce_default")
                .replace("{user}", &mention),
        };
        let text = format!("{text}\n-# {}", lang.get("bot.bday_test_notice"));

        let mut message = Message::default().notifying(Mentions::of_member(celebrated.id()));
        let image = self.image_url.map(str::to_string);
        if self.has_embed {
            // A name in an embed notifies nobody: it stays in the text of the message.
            message.content = Some(mention);
            message.embeds = vec![Embed {
                description: Some(text),
                color: self.color.map_or(USUAL_COLOR, color_in),
                image,
                ..Embed::default()
            }];
        } else {
            message.content = Some(text);
            message.embeds.extend(image.map(|image| Embed {
                color: USUAL_COLOR,
                image: Some(image),
                ..Embed::default()
            }));
        }
        message
    }
}

/// `#RRGGBB` as Discord takes it.
fn color_in(written: &str) -> u32 {
    let digits = written.strip_prefix('#').unwrap_or(written);
    u32::from_str_radix(digits, 16).unwrap_or(USUAL_COLOR)
}

/// One of `texts` at random, the first one when the system can't draw.
fn drawn<'a>(texts: &[&'a str]) -> Option<&'a str> {
    let mut number = [0u8; 4];
    if getrandom::fill(&mut number).is_err() {
        return texts.first().copied();
    }
    let at = (u32::from_le_bytes(number) as usize).checked_rem(texts.len())?;
    texts.get(at).copied()
}

/// `POST /birthdays/panel`: `{ channelId, text }`, the usual text without one.
pub async fn post_panel(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    limited(&PANELS, guild_id)?;
    let channel_id = sent.get("channelId").and_then(Value::as_str);
    let own_text = cut_text(text(sent.get("text")), LONGEST_PANEL);
    let channel = match channel_id {
        Some(channel_id) => channels::to_write_in(guild_id, channel_id).await?,
        None => None,
    };
    let Some(channel) = channel else {
        return Err(refused(StatusCode::BAD_REQUEST, "bday_channel_unavailable"));
    };

    let lang = language::spoken_on(db, guild_id).await;
    let said = if own_text.is_empty() {
        lang.get("bot.bday_panel_text").into_owned()
    } else {
        own_text.to_string()
    };
    let button = Button::new(
        Style::Primary,
        PANEL_BUTTON,
        lang.get("bot.bday_panel_button"),
    );
    let panel = Message::text(said).with_components(vec![Component::buttons(vec![button])]);
    messages::post(&channel.id, &panel).await?;

    let own = if own_text.is_empty() {
        ""
    } else {
        " (texte personnalisé)"
    };
    let details = format!("Message permanent publié dans #{}{own}.", channel.name);
    let entry = journal::Entry {
        module: "Anniversaires",
        action: "Message d'inscription Anniversaires",
        details: &details,
        kind: "Manuel",
        channel_id: Some(&channel.id),
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

#[derive(Serialize)]
struct MadeRole<'a> {
    #[serde(flatten)]
    settings: ChangedSettings<'a>,
    created: bool,
}

/// `POST /birthdays/role`: makes the role of the day and saves it at once, unless the
/// server already has the one of its settings.
pub async fn create_role(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, BIRTHDAYS).await?;
    let known = server::ask_server(guild_id).await?;
    let Some(server) = known else {
        return Err(refused(StatusCode::NOT_FOUND, "bday_guild_not_found"));
    };
    let key = format!("birthday-role:{guild_id}");
    let Some(_under_way) = UnderWay::start(&key) else {
        return Err(refused(StatusCode::CONFLICT, "bday_role_busy"));
    };
    if let Some(pause) = Pause::running(&engine, &key).await {
        let minutes = pause.minutes();
        return Err(refused_with(
            StatusCode::TOO_MANY_REQUESTS,
            "bday_role_cooldown",
            &[&pause.by, &minutes.to_string()],
            json!({ "minutes": minutes, "by": pause.by }),
        ));
    }
    if !BotReach::on(guild_id).await?.has(MANAGE_ROLES) {
        const LACKING: &str = "Gérer les rôles";
        return Err(refused_with(
            StatusCode::BAD_REQUEST,
            "bday_bot_missing_permissions",
            &[LACKING],
            json!({ "permissions": LACKING }),
        ));
    }

    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let role_id = saved.as_ref().and_then(|saved| saved.role_id.as_deref());
    let is_there = role_id.is_some_and(|id| server.roles.iter().any(|role| role.id == id));
    let (saved, server) = if is_there {
        (saved, server)
    } else {
        let saved = make_role(&engine, &member, &key).await?;
        // With the role just made.
        let server = server::ask_server(guild_id).await?.unwrap_or(server);
        (Some(saved), server)
    };

    let bot = bot_rights::on_server(guild_id).await;
    let role_id = saved.as_ref().and_then(|saved| saved.role_id.as_deref());
    Ok(Json(MadeRole {
        settings: ChangedSettings {
            config: shown(saved.as_ref()),
            role_manageable: role_manageable(role_id, Some(&server), bot.as_ref()),
        },
        created: !is_there,
    })
    .into_response())
}

/// Makes the role, in the language of the server since its members see it, and saves it
/// at once: a role nothing names would stay there for good.
async fn make_role(
    engine: &AEngine,
    member: &InGuild,
    key: &str,
) -> Result<config::Model, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let session = &member.session;
    let lang = language::spoken_on(db, guild_id).await;
    let who = format!("{} ({})", session.username, session.user_id);
    let name = lang.get("bot.bday_role_name").into_owned();
    // Without any permission: the bot can always give it.
    let role = RoleSettings {
        name: Some(name.clone()),
        permissions: Some(0),
        color: Some(ROLE_COLOR),
        ..RoleSettings::default()
    };
    let reason = lang.get("bot.bday_role_reason").replace("{user}", &who);
    let role_id = role_changes::create(guild_id, &role, &reason).await?;

    let row = config::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        role_id: Set(Some(role_id)),
        ..Default::default()
    };
    let saved = create_or_change(db, row, &[config::Column::GuildId]).await?;
    Pause::start(engine, key, &session.username).await;
    let details = format!("Rôle créé : @{name}");
    let action = "Création du rôle d'anniversaire";
    journal::note_by_hand(db, member, "Anniversaires", action, &details).await;
    forget_server_at_once(engine, guild_id).await;
    Ok(saved)
}
