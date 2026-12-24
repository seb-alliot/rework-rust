//! The modules drawn from the analysis.
use super::action_cards::channels_keeping;
use page_settings_cards::{
    self as settings_cards, Card, Config, Field, HeaderSwitch, Row, choice, fields, number,
    single_choice_field,
};
use pages_core::dashboard::shared::{
    forms::form_choices::{self, Choice},
    page::member_visit::Visit,
    writing::translated_texts::text,
};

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
    let mut distress_channel = single_choice_field(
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
