//! The settings of AegisAI, and the modules drawn from it.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::Scale;
use crate::pages::dashboard::{
    security::settings_cards::{
        self, Card, Config, Field, HeaderSwitch, Row, choice, fields, many, number, place, switch,
        when,
    },
    shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        translated_texts::text,
    },
};

/// What the bot takes when it has nothing saved.
pub fn defaults() -> Config {
    let Value::Object(defaults) = json!({
        "enabled": false,
        "trainingConsent": null,
        "reviewThreshold": 80,
        "autoThreshold": 95,
        "autoAction": "DELETE_AND_WARN",
        "warnWeight": 2,
        "timeoutMinutes": 10,
        "notifyMember": true,
        "reviewChannelId": null,
        "exemptChannelIds": [],
        "exemptRoleIds": [],
        "analyzeMessages": true,
        "analyzeThreads": true,
        "analyzeVoiceChats": true,
        "analyzeExempt": true,
        "analyzeEdits": true,
        "analyzeNicknames": false,
        "analyzeTickets": true,
        "ticketPriorityBoost": false,
        "conflictEnabled": false,
        "conflictWindowSec": 120,
        "conflictMessageThreshold": 4,
        "conflictSlowmodeSec": 10,
        "conflictDurationMin": 10,
        "harassmentEnabled": false,
        "harassmentWindowMin": 30,
        "harassmentThreshold": 3,
        "harassmentAction": "ALERT",
        "harassmentLongDays": 30,
        "harassmentLongThreshold": 5,
        "distressEnabled": false,
        "distressThreshold": 95,
        "distressChannelId": null,
        "distressCooldownHours": 24,
    }) else {
        unreachable!()
    };
    defaults
}

/// The presets of sensitivity (`aegisFormat.ts`): review, then automatic.
const PRESETS: [(&str, i64, i64); 3] = [
    ("tolerant", 88, 97),
    ("balanced", 80, 95),
    ("strict", 70, 90),
];

#[derive(Serialize)]
pub struct Settings {
    /// As `components/actions/segmented.html` takes them.
    presets: Vec<Preset>,
    preset: &'static str,
    review: i64,
    auto: i64,
    scale: Scale,
    action: Card,
    scope: Card,
    exempt: Card,
}

#[derive(Serialize)]
struct Preset {
    value: &'static str,
    label: String,
    icon: &'static str,
    title: &'static str,
    /// The thresholds it sets, for the page's script.
    review: i64,
    auto: i64,
}

impl Settings {
    /// `config`, with the places its fields offer.
    pub async fn load(visit: &Visit, config: &Config) -> Self {
        let (channels, places, roles) = tokio::join!(
            form_choices::text_channels(visit),
            form_choices::categories_and_channels(visit),
            form_choices::roles(visit),
        );
        Self::of(
            config,
            &channels.unwrap_or_default(),
            &places.unwrap_or_default(),
            &roles.unwrap_or_default(),
        )
    }

    pub fn cards(&self) -> [&Card; 3] {
        [&self.action, &self.scope, &self.exempt]
    }

    fn of(config: &Config, channels: &[Choice], places: &[Choice], roles: &[Choice]) -> Self {
        let review = settings_cards::whole(config, "reviewThreshold").unwrap_or(80);
        let auto = settings_cards::whole(config, "autoThreshold").unwrap_or(95);
        let preset = PRESETS
            .iter()
            .find(|(_, r, a)| *r == review && *a == auto)
            .map_or("custom", |(id, ..)| *id);
        let mut presets: Vec<Preset> = PRESETS
            .iter()
            .map(|&(value, review, auto)| Preset {
                value,
                label: text(&format!("aegis_preset_{value}")),
                icon: "",
                title: "",
                review,
                auto,
            })
            .collect();
        presets.push(Preset {
            value: "custom",
            label: text("aegis_preset_custom"),
            icon: "",
            title: "",
            review: -1,
            auto: -1,
        });
        let mut cards = [
            action(config, channels),
            scope(config),
            exempt(config, places, roles),
        ];
        settings_cards::settle(&mut cards, config);
        let [action, scope, exempt] = cards;
        Self {
            presets,
            preset,
            review,
            auto,
            scale: Scale::of(review, auto),
            action,
            scope,
            exempt,
        }
    }
}

/// A channel the config names, kept in the list even when it's gone.
fn channels_keeping(config: &Config, name: &str, channels: &[Choice]) -> Vec<Choice> {
    let saved = config.get(name).and_then(Value::as_str).map(str::to_string);
    keeping(channels.to_vec(), &[&saved], "")
}

fn action(config: &Config, channels: &[Choice]) -> Card {
    let mut weight = choice(
        config,
        "warnWeight",
        "aegis_warn_weight",
        &[
            ("0", "da_automod_warn_weight_0"),
            ("1", "aegis_weight_1"),
            ("2", "aegis_weight_2"),
            ("3", "aegis_weight_3"),
        ],
        "aegis_warn_weight_hint",
    );
    if let Field::Choice { sent, options, .. } = &mut weight {
        *sent = "number";
        let saved = settings_cards::whole(config, "warnWeight")
            .unwrap_or(2)
            .to_string();
        options
            .iter_mut()
            .for_each(|option| option.picked = option.value == saved);
    }
    let mut review_channel = place(
        config,
        "reviewChannelId",
        "aegis_review_channel",
        &channels_keeping(config, "reviewChannelId", channels),
        "aegis_review_channel_hint",
    );
    if let Field::Choice { options, .. } = &mut review_channel
        && let Some(first) = options.first_mut()
    {
        first.label = text("aegis_channel_placeholder");
    }
    Card::new(
        text("aegis_action_title"),
        "aegis_action_desc",
        "gavel",
        vec![
            fields(
                1,
                vec![choice(
                    config,
                    "autoAction",
                    "aegis_action_label",
                    &[
                        ("DELETE", "aegis_action_delete"),
                        ("DELETE_AND_WARN", "aegis_action_warn"),
                        ("DELETE_AND_TIMEOUT", "aegis_action_timeout"),
                    ],
                    "",
                )],
            ),
            Row::Fields {
                columns: 1,
                boxed: false,
                with_any: "",
                when: when("autoAction", "DELETE_AND_WARN"),
                fields: vec![weight],
            },
            Row::Fields {
                columns: 1,
                boxed: false,
                with_any: "",
                when: when("autoAction", "DELETE_AND_TIMEOUT"),
                fields: vec![number(
                    config,
                    "timeoutMinutes",
                    "aegis_timeout_minutes",
                    1,
                    40320,
                    "",
                )],
            },
            switch(
                config,
                "notifyMember",
                "aegis_notify_member",
                "aegis_notify_member_desc",
            ),
            fields(1, vec![review_channel]),
        ],
    )
}

fn scope(config: &Config) -> Card {
    let while_on = |name: &'static str, label: &str, field: &'static str| {
        let mut row = switch(config, name, label, &format!("{label}_desc"));
        if let Row::Switch { when: shown, .. } = &mut row {
            *shown = when(field, "on");
        }
        row
    };
    Card::new(
        text("aegis_scope_title"),
        "aegis_scope_desc",
        "search",
        vec![
            switch(
                config,
                "analyzeMessages",
                "aegis_messages",
                "aegis_messages_desc",
            ),
            while_on("analyzeThreads", "aegis_threads", "analyzeMessages"),
            while_on("analyzeVoiceChats", "aegis_voice_chats", "analyzeMessages"),
            switch(
                config,
                "analyzeExempt",
                "aegis_exempt_scope",
                "aegis_exempt_scope_desc",
            ),
            switch(config, "analyzeEdits", "aegis_edits", "aegis_edits_desc"),
            switch(
                config,
                "analyzeNicknames",
                "aegis_nicknames",
                "aegis_nicknames_desc",
            ),
            switch(
                config,
                "analyzeTickets",
                "aegis_tickets",
                "aegis_tickets_desc",
            ),
            while_on(
                "ticketPriorityBoost",
                "aegis_ticket_boost",
                "analyzeTickets",
            ),
        ],
    )
}

fn exempt(config: &Config, places: &[Choice], roles: &[Choice]) -> Card {
    Card::new(
        text("aegis_exempt_title"),
        "aegis_exempt_desc",
        "unlock",
        vec![fields(
            1,
            vec![
                many(
                    config,
                    "exemptChannelIds",
                    "aegis_exempt_channels",
                    places,
                    "aegis_exempt_channels_placeholder",
                    "",
                ),
                many(
                    config,
                    "exemptRoleIds",
                    "aegis_exempt_roles",
                    roles,
                    "aegis_exempt_roles_placeholder",
                    "",
                ),
            ],
        )],
    )
}

/// A card turned on in its header; its fields stay shown, dimmed while off.
fn module(
    config: &Config,
    name: &'static str,
    title: &str,
    icon: &'static str,
    rows: Vec<Row>,
) -> Card {
    let mut card = Card::new(
        text(title),
        &format!("{}_desc", title.trim_end_matches("_title")),
        icon,
        rows,
    );
    card.switch = Some(HeaderSwitch {
        name,
        on: settings_cards::is_on(config, name),
    });
    card
}

/// The modules drawn from AegisAI, with the channels they offer.
pub async fn load_modules(visit: &Visit, config: &Config) -> Vec<Card> {
    let channels = form_choices::text_channels(visit).await;
    modules(config, &channels.unwrap_or_default())
}

fn modules(config: &Config, channels: &[Choice]) -> Vec<Card> {
    let mut distress_channel = place(
        config,
        "distressChannelId",
        "aegis_distress_channel",
        &channels_keeping(config, "distressChannelId", channels),
        "aegis_distress_channel_hint",
    );
    if let Field::Choice { options, .. } = &mut distress_channel
        && let Some(first) = options.first_mut()
    {
        first.label = text("aegis_review_channel");
    }
    vec![
        module(
            config,
            "conflictEnabled",
            "aegis_conflict_title",
            "flame",
            vec![fields(
                2,
                vec![
                    number(
                        config,
                        "conflictMessageThreshold",
                        "aegis_conflict_threshold",
                        2,
                        30,
                        "",
                    ),
                    number(
                        config,
                        "conflictWindowSec",
                        "aegis_conflict_window",
                        30,
                        900,
                        "",
                    ),
                    number(
                        config,
                        "conflictSlowmodeSec",
                        "aegis_conflict_slowmode",
                        1,
                        21600,
                        "",
                    ),
                    number(
                        config,
                        "conflictDurationMin",
                        "aegis_conflict_duration",
                        1,
                        240,
                        "",
                    ),
                ],
            )],
        ),
        module(
            config,
            "harassmentEnabled",
            "aegis_harassment_title",
            "target",
            vec![fields(
                2,
                vec![
                    number(
                        config,
                        "harassmentThreshold",
                        "aegis_harassment_threshold",
                        2,
                        20,
                        "",
                    ),
                    number(
                        config,
                        "harassmentWindowMin",
                        "aegis_harassment_window",
                        5,
                        1440,
                        "",
                    ),
                    choice(
                        config,
                        "harassmentAction",
                        "aegis_harassment_action",
                        &[
                            ("ALERT", "aegis_harassment_alert"),
                            ("TIMEOUT", "aegis_harassment_timeout"),
                        ],
                        "",
                    ),
                    number(
                        config,
                        "harassmentLongThreshold",
                        "aegis_harassment_long_threshold",
                        3,
                        100,
                        "aegis_harassment_long_hint",
                    ),
                    number(
                        config,
                        "harassmentLongDays",
                        "aegis_harassment_long_days",
                        1,
                        180,
                        "",
                    ),
                ],
            )],
        ),
        module(
            config,
            "distressEnabled",
            "aegis_distress_title",
            "heart",
            vec![
                fields(
                    1,
                    vec![
                        number(
                            config,
                            "distressThreshold",
                            "aegis_distress_threshold",
                            50,
                            100,
                            "",
                        ),
                        distress_channel,
                        number(
                            config,
                            "distressCooldownHours",
                            "aegis_distress_cooldown",
                            1,
                            168,
                            "",
                        ),
                    ],
                ),
                Row::Callout {
                    text: text("aegis_distress_note"),
                    level: "info",
                    when: None,
                },
            ],
        ),
    ]
}
