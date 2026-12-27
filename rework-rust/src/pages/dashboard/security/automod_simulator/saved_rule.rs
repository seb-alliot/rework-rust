//! The rule of the server, read and saved where its kind keeps it.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    Answer,
    rule_in_service::{InService, rule},
    tried_rule::{SimField, fields_of},
};
use base_web::response::Failure;
use dashboard_frame::{security::answers::from_bot, visit::member_visit::Visit};
use guild_automod as automod;
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use page_settings_cards::{Config, read_sent};
use tools::{answers::route_answers::read_answer, writing::translated_texts::text};

/// Has the bot save the rule, which it copies to Discord's AutoMod.
pub(super) async fn save_rule(visit: &Visit, request: &Page, kind: &str) -> Result<Value, Failure> {
    let Some((switch, names)) = saved_under(kind) else {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &text("save_failed"),
        ));
    };
    let (fields, _) = fields_of(visit, kind).await?;
    let settings = fields.iter().map(SimField::setting).collect();
    let mut sent = read_sent(request, [], settings).await?;
    let mut body = Config::new();
    body.insert(switch.to_string(), true.into());
    for (name, saved) in names {
        let value = sent.remove(*name).unwrap_or_default();
        body.insert((*saved).to_string(), value);
    }
    visit
        .send_to_bot(Method::PATCH, "/automod", &Value::Object(body))
        .await
        .map_err(from_bot)
}

/// The switch of the rule `kind` in the filters, then each of its fields with the
/// setting it is saved under. `None` for a rule the filters don't have.
pub(super) fn saved_under(
    kind: &str,
) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    Some(match kind {
        "spam" => (
            "spamEnabled",
            &[
                ("limit", "spamLimit"),
                ("intervalSeconds", "spamIntervalSeconds"),
            ],
        ),
        "links" => ("linksEnabled", &[("whitelist", "linksWhitelist")]),
        "caps" => (
            "capsEnabled",
            &[
                ("thresholdPercent", "capsThresholdPercent"),
                ("minLength", "capsMinLength"),
            ],
        ),
        "emojis" => ("emojisEnabled", &[("limit", "emojisLimit")]),
        "mentions" => ("mentionsEnabled", &[("limit", "mentionsLimit")]),
        "keywords" => (
            "customWordsEnabled",
            &[
                ("keywords", "customWords"),
                ("allowList", "customWordsAllowList"),
            ],
        ),
        _ => return None,
    })
}

/// `rule`, with the settings of the server; `None` when they can't be read.
pub(super) async fn saved_rule(
    visit: &Visit,
    kind: &str,
) -> Option<(Vec<SimField>, Option<InService>)> {
    let (automod, raid) = tokio::join!(
        read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
        async {
            if kind == "scam" {
                read_answer::<Answer>(raid_protection::settings::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                ))
                .await
            } else {
                None
            }
        },
    );
    let scam = raid.map(|raid| raid.config).unwrap_or_default();
    Some(rule(kind, &automod?.config, &scam))
}
