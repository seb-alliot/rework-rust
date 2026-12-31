//! The nodes that read the server: a role, a channel, what is known of a member…
use runique::{
    chrono::{Datelike, Timelike, Weekday},
    prelude::{LazyLock, Regex, Utc, serde_json::Value},
};

use super::{input, outputs};
use crate::{
    effects::{Effects, Inputs, Outputs, Refused},
    graph::Node,
    values::{ChannelValue, MemberValue, MessageValue, as_text, days_since, written},
};
use base_writing::sent_values::length;

static LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i-u:https?://)\S|(?i-u:discord\.gg/)\S"));
static MENTION: LazyLock<Regex> = LazyLock::new(|| pattern("<@[!&]?[0-9]+>|@everyone|@here"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the pattern is valid")
}

/// What `node` gives, `None` when it isn't one of these.
pub(super) async fn read(
    node: &Node,
    inputs: &Inputs,
    effects: &dyn Effects,
) -> Result<Option<Outputs>, Refused> {
    let given = match node.kind.as_str() {
        "SelectRole" => {
            let role_id = as_text(node.setting("roleId"));
            outputs([("role", written(&effects.role(&role_id).await?))])
        }
        "SelectChannel" => {
            let channel_id = as_text(node.setting("channelId"));
            outputs([("channel", written(&effects.channel(&channel_id).await?))])
        }
        "RankingInfo" => {
            let rankings = effects.rankings().await?;
            outputs([
                ("topMessagesMonth", rankings.messages_of_month.into()),
                ("topVoiceMonth", rankings.voice_of_month.into()),
                ("topThanksMonth", rankings.thanks_of_month.into()),
                ("topXp", rankings.xp.into()),
            ])
        }
        "GuildInfo" => server_info(effects).await?,
        "MemberInfo" => match MemberValue::read(input(inputs, "member")) {
            Some(member) => member_info(member, effects).await?,
            None => nobody(),
        },
        "MessageInfo" => message_info(input(inputs, "message"), effects).await?,
        "ChannelInfo" => channel_info(input(inputs, "channel")),
        _ => return Ok(None),
    };
    Ok(Some(given))
}

/// The hour and the day are those of a clock on the server's wall.
async fn server_info(effects: &dyn Effects) -> Result<Outputs, Refused> {
    let server = effects.server().await?;
    let here = Utc::now().with_timezone(&server.zone);
    let (weekday, is_weekend) = match here.weekday() {
        Weekday::Mon => ("lundi", false),
        Weekday::Tue => ("mardi", false),
        Weekday::Wed => ("mercredi", false),
        Weekday::Thu => ("jeudi", false),
        Weekday::Fri => ("vendredi", false),
        Weekday::Sat => ("samedi", true),
        Weekday::Sun => ("dimanche", true),
    };
    Ok(outputs([
        ("name", server.name.into()),
        ("memberCount", server.member_count.into()),
        ("hour", here.hour().into()),
        ("weekday", weekday.into()),
        ("isWeekend", is_weekend.into()),
    ]))
}

async fn member_info(member: MemberValue, effects: &dyn Effects) -> Result<Outputs, Refused> {
    // Whole roles, so that what comes next can use them.
    let mut roles = Vec::new();
    for role_id in &member.role_ids {
        if let Some(role) = effects.role(role_id).await? {
            roles.push(written(&role));
        }
    }
    let risk = effects.risk(&member.id).await?;
    let level = effects.level(&member.id).await?;
    let now = Utc::now().timestamp_millis();
    let account_age = days_since(member.account_created_at, now);
    let joined_ago = days_since(member.joined_at, now);
    Ok(outputs([
        ("displayName", member.display_name.into()),
        ("tag", member.tag.into()),
        ("id", member.id.into()),
        ("accountAgeDays", account_age.into()),
        ("joinedDaysAgo", joined_ago.into()),
        ("isBot", member.is_bot.into()),
        ("hasAvatar", member.has_avatar.unwrap_or(true).into()),
        ("riskScore", risk.into()),
        ("roles", roles.into()),
        ("serverTag", member.server_tag.unwrap_or_default().into()),
        (
            "hasServerTag",
            member.has_server_tag.unwrap_or_default().into(),
        ),
        ("isBooster", member.is_booster.unwrap_or_default().into()),
        ("isAdmin", member.is_admin.unwrap_or_default().into()),
        ("roleCount", member.role_count.unwrap_or_default().into()),
        ("level", level.into()),
    ]))
}

/// Without a member, everything is empty.
fn nobody() -> Outputs {
    outputs([
        ("displayName", "".into()),
        ("tag", "".into()),
        ("id", "".into()),
        ("accountAgeDays", 0.into()),
        ("joinedDaysAgo", 0.into()),
        ("isBot", false.into()),
        ("hasAvatar", true.into()),
        ("riskScore", 0.into()),
        ("roles", Value::Array(Vec::new())),
        ("serverTag", "".into()),
        ("hasServerTag", false.into()),
        ("isBooster", false.into()),
        ("isAdmin", false.into()),
        ("roleCount", 0.into()),
        ("level", 0.into()),
    ])
}

async fn message_info(message: &Value, effects: &dyn Effects) -> Result<Outputs, Refused> {
    let Some(message) = MessageValue::read(message) else {
        return Ok(outputs([
            ("content", "".into()),
            ("author", Value::Null),
            ("channel", Value::Null),
            ("length", 0.into()),
            ("hasLink", false.into()),
            ("hasAttachment", false.into()),
            ("hasMention", false.into()),
        ]));
    };
    let author = if message.author_id.is_empty() {
        None
    } else {
        effects.member(&message.author_id).await?
    };
    let channel = if message.channel_id.is_empty() {
        None
    } else {
        effects.channel(&message.channel_id).await?
    };
    let content = message.content;
    let has_attachment = message.attachment_count.is_some_and(|count| count > 0);
    Ok(outputs([
        ("author", written(&author)),
        ("channel", written(&channel)),
        ("length", length(&content).into()),
        ("hasLink", LINK.is_match(&content).into()),
        ("hasAttachment", has_attachment.into()),
        ("hasMention", MENTION.is_match(&content).into()),
        ("content", content.into()),
    ]))
}

fn channel_info(channel: &Value) -> Outputs {
    let (name, id, category) = match ChannelValue::read(channel) {
        Some(channel) => (channel.name, channel.id, channel.category_name),
        None => Default::default(),
    };
    outputs([
        ("name", name.into()),
        ("id", id.into()),
        ("categoryName", category.unwrap_or_default().into()),
    ])
}
