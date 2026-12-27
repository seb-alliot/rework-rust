//! What everyone sees of the moderation: its recap, and its public journal.
use super::Places;
use page_settings_cards::{
    Card, Config, Field, FieldButton, Label, Labels, Row, choice, fields, number, number_choice,
    shown_when, single_choice_field, switch, ticks,
};
use tools::writing::translated_texts::text;

const FREQUENCIES: Labels = &[("weekly", "rsg_tr_weekly"), ("monthly", "rsg_tr_monthly")];

/// The bot counts them from Sunday.
const WEEKDAYS: Labels = &[
    ("1", "rsg_day_1"),
    ("2", "rsg_day_2"),
    ("3", "rsg_day_3"),
    ("4", "rsg_day_4"),
    ("5", "rsg_day_5"),
    ("6", "rsg_day_6"),
    ("0", "rsg_day_0"),
];

const SANCTIONS: Labels = &[
    ("WARN", "rsg_type_WARN"),
    ("TIMEOUT", "rsg_type_TIMEOUT"),
    ("KICK", "rsg_type_KICK"),
    ("BAN", "rsg_type_BAN"),
    ("TEMP_BAN", "rsg_type_TEMP_BAN"),
    ("SOFTBAN", "rsg_type_SOFTBAN"),
    ("JAIL", "rsg_type_JAIL"),
];

const SOURCES: Labels = &[
    ("MANUAL", "rsg_src_MANUAL"),
    ("AUTOMOD", "rsg_src_AUTOMOD"),
    ("ANTISPAM", "rsg_src_ANTISPAM"),
    ("ANTISCAM", "rsg_src_ANTISCAM"),
    ("ANTIRAID", "rsg_src_ANTIRAID"),
    ("AI", "rsg_src_AI"),
    ("OTHER", "rsg_src_OTHER"),
];

/// `page`: the address of the anti-raid, where a channel is asked for.
pub fn transparency(config: &Config, places: &Places, page: &str) -> Card {
    let channel = |name, label, target| {
        let mut field = single_choice_field(config, name, label, places.channels, "");
        if let Field::Choice { button, .. } = &mut field {
            *button = Some(FieldButton {
                label: text("rsg_tr_create_channel"),
                form: "raid-actions",
                address: format!("{page}/transparency/channel/{target}"),
            });
        }
        field
    };
    let recap = vec![
        channel("recapChannelId", "rsg_tr_recap_channel", "recap"),
        choice(config, "recapFrequency", "rsg_tr_recap", FREQUENCIES, ""),
        month_day(config),
        weekday(config),
        number(config, "recapHour", "rsg_tr_hour", 0, 23, ""),
    ];
    let shown_with_journal = |mut row: Row| {
        if let Row::Fields { when, .. } | Row::Switch { when, .. } | Row::Chips { when, .. } =
            &mut row
        {
            *when = shown_when("modlogEnabled", "on");
        }
        row
    };
    let listed = |name, label, values| Row::Chips {
        name,
        labels: vec![Label {
            text: text(label),
            when: None,
        }],
        chips: ticks(config, name, values),
        help: String::new(),
        warning: None,
        when: None,
    };
    let modlog = [
        fields(
            1,
            vec![channel(
                "modlogChannelId",
                "rsg_tr_modlog_channel",
                "modlog",
            )],
        ),
        listed("modlogTypes", "rsg_tr_types", SANCTIONS),
        listed("modlogSources", "rsg_tr_sources", SOURCES),
        switch(
            config,
            "modlogShowReason",
            "rsg_tr_show_reason",
            "rsg_tr_show_reason_help",
        ),
        switch(
            config,
            "modlogShowModerator",
            "rsg_tr_show_moderator",
            "rsg_tr_show_moderator_help",
        ),
    ];
    let mut rows = vec![
        switch(config, "recapEnabled", "rsg_tr_recap", "rsg_tr_recap_help"),
        Row::Fields {
            columns: 2,
            boxed: false,
            with_any: "",
            when: shown_when("recapEnabled", "on"),
            fields: recap,
        },
        switch(
            config,
            "modlogEnabled",
            "rsg_tr_modlog",
            "rsg_tr_modlog_help",
        ),
    ];
    rows.extend(modlog.map(shown_with_journal));
    Card::new(text("rsg_tr_title"), "rsg_tr_desc", "eye", rows)
}

fn month_day(config: &Config) -> Field {
    let mut field = number(config, "recapMonthDay", "rsg_tr_month_day", 1, 28, "");
    if let Field::Number { when, .. } = &mut field {
        *when = shown_when("recapFrequency", "monthly");
    }
    field
}

fn weekday(config: &Config) -> Field {
    let mut field = number_choice(config, "recapWeekday", "rsg_tr_weekday", WEEKDAYS, "");
    if let Field::Choice { when, .. } = &mut field {
        *when = shown_when("recapFrequency", "weekly");
    }
    field
}
