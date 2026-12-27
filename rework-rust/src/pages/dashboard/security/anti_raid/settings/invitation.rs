//! The invitation made from the page: who may use it, and what it gives.
use runique::prelude::serde_json::json;

use super::Places;
use page_settings_cards::{
    Card, Config, Field, Label, Labels, Row, chips, fields, message, number, number_choice,
    single_choice_field, switch,
};
use tools::writing::translated_texts::text;

/// How long it lasts, in seconds; 0 for one that doesn't end.
const DURATIONS: Labels = &[
    ("1800", "30 min"),
    ("3600", "1 h"),
    ("21600", "6 h"),
    ("43200", "12 h"),
    ("86400", "1 j"),
    ("604800", "7 j"),
    ("0", "arx_invite_create_never"),
];

/// The most members one invitation lets in, 0 being any number.
const MOST_USES: i64 = 100;

pub fn invitation(places: &Places) -> Card {
    let nothing_yet = json!({ "maxAgeSec": 86400, "maxUses": 0 });
    let config: Config = nothing_yet.as_object().cloned().unwrap_or_default();
    let config = &config;
    let mut channel = single_choice_field(
        config,
        "channelId",
        "arx_invite_create_channel",
        places.channels,
        "",
    );
    if let Field::Choice { options, .. } = &mut channel
        && let Some(none) = options.first_mut()
    {
        none.label = text("arx_invite_create_channel_ph");
    }
    Card::new(
        text("arx_invite_create_title"),
        "arx_invite_create_desc",
        "link",
        vec![
            fields(
                3,
                vec![
                    channel,
                    number_choice(
                        config,
                        "maxAgeSec",
                        "arx_invite_create_expires",
                        DURATIONS,
                        "",
                    ),
                    number(
                        config,
                        "maxUses",
                        "arx_invite_create_uses",
                        0,
                        MOST_USES,
                        "",
                    ),
                ],
            ),
            switch(
                config,
                "temporary",
                "arx_invite_create_temporary",
                "arx_invite_create_temporary_help",
            ),
            Row::Chips {
                name: "roleIds",
                labels: vec![Label {
                    text: text("arx_invite_create_roles"),
                    when: None,
                }],
                chips: chips(config, "roleIds", places.roles),
                help: String::new(),
                warning: None,
                when: None,
            },
            fields(
                1,
                vec![message(
                    config,
                    "allowedUsers",
                    "arx_invite_create_users",
                    "arx_invite_create_users_help",
                )],
            ),
        ],
    )
}
