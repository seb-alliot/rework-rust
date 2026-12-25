//! What the page sends of a campaign, read as the bot reads it.
use runique::prelude::serde_json::{Map, Value};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use base::common::{
    database::db::now,
    web::{
        response::Failure,
        sent_values::{cut_text, date_in, number, text},
    },
    writing::format::strings_in,
};
use entities_channels::{campaign, campaign_step as step, campaign_step::CampaignDelivery};

const LONGEST_NAME: usize = 120;
const LONGEST_DESCRIPTION: usize = 500;
const LONGEST_CODE: usize = 30;
const LONGEST_MESSAGE: usize = 2000;
const LONGEST_EMBED_TITLE: usize = 256;
const LONGEST_EMBED_TEXT: usize = 4096;
const LONGEST_ADDRESS: usize = 500;
/// The roles and the servers of each list.
const MOST_IDS: usize = 50;

pub(super) fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// The texts of a list that aren't blank, as they were sent.
pub(super) fn ids(sent: &Value) -> Vec<String> {
    strings_in(sent)
        .filter(|id| !id.trim().is_empty())
        .take(MOST_IDS)
        .map(str::to_string)
        .collect()
}

/// A whole number of at least 0; `None`, no limit, for an empty field.
fn limit(sent: &Value) -> Option<i32> {
    if sent.is_null() || sent.as_str() == Some("") {
        return None;
    }
    // The conversion keeps what is too large at the largest number.
    number(Some(sent)).map(|number| number.floor().max(0.0) as i32)
}

/// The fields sent, those left out being left as they are. A campaign has a
/// name: an empty one is refused.
pub(super) fn fields(body: &Value) -> Result<campaign::ActiveModel, Failure> {
    let mut row = campaign::ActiveModel {
        ..Default::default()
    };
    if let Some(name) = body.get("name").filter(|sent| sent.is_string()) {
        let name = cut_text(text(Some(name)), LONGEST_NAME);
        if name.is_empty() {
            return Err(bad_request(&t("api.campaign_name_missing")));
        }
        row.name = Set(name.to_string());
    }
    if let Some(sent) = body.get("description") {
        let description = sent
            .as_str()
            .map(|_| cut_text(text(Some(sent)), LONGEST_DESCRIPTION));
        row.description = Set(description.map(str::to_string));
    }
    if let Some(sent) = body.get("startAt") {
        let start = sent
            .as_str()
            .filter(|date| !date.is_empty())
            .map(|date| date_in(date).ok_or_else(|| bad_request(&t("api.campaign_date_invalid"))))
            .transpose()?;
        row.start_at = Set(start);
    }
    if let Some(sent) = body.get("audienceRoleIds") {
        row.audience_role_ids = Set(Some(ids(sent)));
    }
    if let Some(sent) = body.get("audienceExcludeRoleIds") {
        row.audience_exclude_role_ids = Set(Some(ids(sent)));
    }
    if let Some(sent) = body.get("audienceMinLevel") {
        row.audience_min_level = Set(limit(sent));
    }
    if let Some(sent) = body.get("audienceMinTenureDays") {
        row.audience_min_tenure_days = Set(limit(sent));
    }
    if let Some(sent) = body.get("audienceInactiveDays") {
        row.audience_inactive_days = Set(limit(sent));
    }
    if let Some(sent) = body.get("targetGuildIds") {
        row.target_guild_ids = Set(Some(ids(sent)));
    }
    if let Some(sent) = body.get("inviteCode") {
        let code = cut_text(text(Some(sent)), LONGEST_CODE);
        row.invite_code = Set((!code.is_empty()).then(|| code.to_string()));
    }
    Ok(row)
}

/// The steps sent, in their order. One without a text, or meant for a channel
/// it doesn't name, is refused now: at the time it is due, nobody would see it
/// fail.
pub(super) fn steps(sent: Option<&Value>) -> Result<Vec<step::ActiveModel>, Failure> {
    let sent = sent
        .and_then(Value::as_array)
        .filter(|steps| !steps.is_empty())
        .ok_or_else(|| bad_request(&t("api.campaign_without_step")))?;
    let at = now();
    let mut steps = Vec::with_capacity(sent.len());
    for (one, position) in sent.iter().zip(0_i32..) {
        let place = (position + 1).to_string();
        let content = cut_text(text(one.get("content")), LONGEST_MESSAGE);
        if content.is_empty() {
            return Err(bad_request(&tf(
                "api.campaign_step_without_text",
                &[&place],
            )));
        }
        let is_direct = one.get("delivery").and_then(Value::as_str) == Some("DM");
        let channel_id = text(one.get("channelId"));
        if !is_direct && channel_id.is_empty() {
            return Err(bad_request(&tf(
                "api.campaign_step_without_channel",
                &[&place],
            )));
        }
        steps.push(step::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            position: Set(position),
            // Below 0 for what is sent ahead of the campaign's date.
            offset_minutes: Set(number(one.get("offsetMinutes")).unwrap_or(0.0) as i32),
            delivery: Set(if is_direct {
                CampaignDelivery::Dm
            } else {
                CampaignDelivery::Channel
            }),
            channel_id: Set((!channel_id.is_empty()).then(|| channel_id.to_string())),
            content: Set(content.to_string()),
            embed: Set(embed(one.get("embed"))),
            created_at: Set(at),
            updated_at: Set(at),
            ..Default::default()
        });
    }
    Ok(steps)
}

/// The fields of an embed that hold something; `None` when none does.
fn embed(sent: Option<&Value>) -> Option<Value> {
    let sent = sent?;
    let mut embed = Map::new();
    let mut keep = |field: &str, value: &str| {
        if !value.is_empty() {
            embed.insert(field.to_string(), Value::from(value));
        }
    };
    keep(
        "title",
        cut_text(text(sent.get("title")), LONGEST_EMBED_TITLE),
    );
    keep(
        "description",
        cut_text(text(sent.get("description")), LONGEST_EMBED_TEXT),
    );
    let image = sent.get("imageUrl").and_then(Value::as_str);
    let image = image.filter(|address| address.starts_with("https://"));
    keep(
        "imageUrl",
        cut_text(image.unwrap_or_default(), LONGEST_ADDRESS),
    );
    let color = sent.get("color").and_then(Value::as_str);
    let color = color.filter(|color| {
        color.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    });
    keep("color", color.unwrap_or_default());
    (!embed.is_empty()).then_some(Value::Object(embed))
}
