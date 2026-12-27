//! What AegisAI does, where, and who escapes it.
use runique::prelude::serde_json::Value;

use page_settings_cards::{
    self as settings_cards, Card, Config, Field, Row, choice, fields, number,
    several_choices_field, shown_when, single_choice_field, switch,
};
use tools::{
    forms::form_choices::{Choice, with_missing_ids},
    writing::translated_texts::text,
};

/// A channel the config names, kept in the list even when it's gone.
pub(super) fn channels_keeping(config: &Config, name: &str, channels: &[Choice]) -> Vec<Choice> {
    let saved = config.get(name).and_then(Value::as_str);
    with_missing_ids(channels.to_vec(), saved.into_iter(), "")
}

pub(super) fn action(config: &Config, channels: &[Choice]) -> Card {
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
        let saved = settings_cards::whole_number_in(config, "warnWeight")
            .unwrap_or(2)
            .to_string();
        options
            .iter_mut()
            .for_each(|option| option.picked = option.value == saved);
    }
    let mut review_channel = single_choice_field(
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
                when: shown_when("autoAction", "DELETE_AND_WARN"),
                fields: vec![weight],
            },
            Row::Fields {
                columns: 1,
                boxed: false,
                with_any: "",
                when: shown_when("autoAction", "DELETE_AND_TIMEOUT"),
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

/// The models a message goes through.
pub(super) fn models(config: &Config) -> Card {
    let model =
        |name: &'static str, label: &str| switch(config, name, label, &format!("{label}_desc"));
    Card::new(
        text("aegis_models_title"),
        "aegis_models_desc",
        "sparkles",
        vec![
            model("analyzeToxicity", "aegis_model_toxicity"),
            model("analyzeEmotions", "aegis_model_emotions"),
            model("analyzeTopics", "aegis_topics_setting"),
        ],
    )
}

pub(super) fn scope(config: &Config) -> Card {
    let while_on = |name: &'static str, label: &str, field: &'static str| {
        let mut row = switch(config, name, label, &format!("{label}_desc"));
        if let Row::Switch { when: shown, .. } = &mut row {
            *shown = shown_when(field, "on");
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

pub(super) fn exempt(config: &Config, places: &[Choice], roles: &[Choice]) -> Card {
    Card::new(
        text("aegis_exempt_title"),
        "aegis_exempt_desc",
        "unlock",
        vec![fields(
            1,
            vec![
                several_choices_field(
                    config,
                    "exemptChannelIds",
                    "aegis_exempt_channels",
                    places,
                    "aegis_exempt_channels_placeholder",
                    "",
                ),
                several_choices_field(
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
