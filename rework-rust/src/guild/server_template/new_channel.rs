//! `POST /server-template/channel` `{purpose, name?}`: the channel a screen of the setup
//! asks for, when the server has none.
use runique::prelude::{serde_json::Value, *};
use runique::sea_orm::DerivePartialModel;

use crate::{
    check_admin, check_permissions, discord_server_not_found, known_ids, reason_of, refused,
};
use base_discord::{
    requests::changes::Target,
    rights::permissions::{MANAGE_CHANNELS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels,
        server::{self, Server, kind},
    },
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    journal,
    language::spoken_on,
    provisioning::{UnderWay, to_the_end},
    user::access::record,
};

/// Discord takes 100.
const LONGEST_NAME: usize = 90;

/// What a channel is asked for.
struct Purpose {
    sent: &'static str,
    /// Its key among what Kotbo knows of the server: laying the server out later takes it
    /// instead of making another.
    key: &'static str,
    name: &'static str,
    of_staff: bool,
}

const PURPOSES: [Purpose; 3] = [
    Purpose {
        sent: "logs",
        key: "staff.log",
        name: "bot.setup_template_channel_staff_logs",
        of_staff: true,
    },
    Purpose {
        sent: "staffAlerts",
        key: "staff.alerts",
        name: "bot.setup_template_channel_staff_alerts",
        of_staff: true,
    },
    Purpose {
        sent: "drops",
        key: "bots.drops",
        name: "bot.setup_template_channel_drops",
        of_staff: false,
    },
];

#[derive(Serialize)]
pub struct NewChannel {
    pub id: String,
    pub name: String,
    /// Made now, or already there.
    pub created: bool,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    base_staff_role_id: Option<String>,
    moderator_role_id: Option<String>,
    ticket_staff_role_id: Option<String>,
    server_template_refs: Option<Value>,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let made = make(&engine, &member, sent).await?;
    Ok(Json(made).into_response())
}

/// Makes the channel `sent` asks for, or gives the one Kotbo already made for that.
pub async fn make(engine: &AEngine, member: &InGuild, sent: Value) -> Result<NewChannel, Failure> {
    check_admin(member)?;
    let (engine, member) = (AEngine::clone(engine), member.clone());
    to_the_end(async move { run(&engine, &member, &sent).await }).await
}

async fn run(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<NewChannel, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let kept = server::read_again(guild_id).await?;
    let server = (*kept).as_ref().ok_or_else(discord_server_not_found)?;
    let under_way = UnderWay::start(&format!("onboarding-channel:{guild_id}"));
    let _under_way = under_way.ok_or_else(|| {
        let why = "api.server_template_channel_under_way";
        refused(StatusCode::CONFLICT, why)
    })?;
    let purpose = PURPOSES
        .iter()
        .find(|purpose| sent["purpose"] == purpose.sent);
    let purpose = purpose.ok_or_else(|| {
        let why = "api.server_template_unknown_purpose";
        refused(StatusCode::BAD_REQUEST, why)
    })?;
    let lang = spoken_on(db, guild_id).await;
    record(db, &[guild_id]).await?;
    let needed = [(MANAGE_CHANNELS, "bot.y1_audit_perm_manage_channels")];
    check_permissions(guild_id, &needed).await?;

    let settings: Option<Settings> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let settings = settings.ok_or_else(discord_server_not_found)?;
    let known = known_ids::read(settings.server_template_refs.as_ref());
    let already = match known.get(purpose.key) {
        Some(id) => channels::to_write_in(guild_id, id).await?,
        None => None,
    };
    if let Some(channel) = already.filter(|channel| !channel.is_thread()) {
        return Ok(NewChannel {
            id: channel.id,
            name: channel.name,
            created: false,
        });
    }

    let name = cleaned(&sent["name"], LONGEST_NAME);
    let mut wanted = ChannelSettings {
        name: Some(name.unwrap_or_else(|| lang.get(purpose.name).into_owned())),
        kind: Some(kind::TEXT),
        ..ChannelSettings::default()
    };
    if purpose.of_staff {
        // Only a server laid out has that category.
        let category = known.get("staff.category");
        wanted.parent_id = category.filter(|id| server.channel(id).is_some()).cloned();
        wanted.rules = Some(settings.staff_only(server).await?);
    }
    let made = channel_changes::create(guild_id, &wanted, &reason_of(member, lang)).await?;
    known_ids::remember(db, guild_id, purpose.key, &made.id).await;
    let entry = journal::Entry {
        module: "Configuration",
        action: "Salon créé depuis la configuration",
        details: &format!("#{}", made.name),
        kind: "Manuel",
        channel_id: Some(&made.id),
    };
    journal::note(db, member, entry).await;
    Ok(NewChannel {
        id: made.id,
        name: made.name,
        created: true,
    })
}

impl Settings {
    /// Closed to everyone but the bot and the role of the staff.
    async fn staff_only(&self, server: &Server) -> Result<Vec<NewRule>, Failure> {
        let talks = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY;
        let chosen = [
            &self.base_staff_role_id,
            &self.moderator_role_id,
            &self.ticket_staff_role_id,
        ];
        let is_there = |id: &&String| server.roles.iter().any(|role| role.id == **id);
        let staff = chosen.into_iter().flatten().find(is_there);
        let bot_id = server::bot_id().await?;
        let mut rules = vec![
            NewRule::new(Target::Role(server.id()), 0, VIEW_CHANNEL),
            NewRule::new(Target::Member(&bot_id), talks, 0),
        ];
        rules.extend(staff.map(|id| NewRule::new(Target::Role(id), talks, 0)));
        Ok(rules)
    }
}

/// A name as Discord can take it, `None` when nothing is left of it: on one line, and
/// without what makes a mention.
pub(crate) fn cleaned(sent: &Value, longest: usize) -> Option<String> {
    let kept = sent.as_str()?.replace(['<', '>', '@', '`'], "");
    let words: Vec<&str> = kept.split_whitespace().collect();
    let name = words.join(" ");
    let name = cut_text(&name, longest);
    (!name.is_empty()).then(|| name.to_string())
}
