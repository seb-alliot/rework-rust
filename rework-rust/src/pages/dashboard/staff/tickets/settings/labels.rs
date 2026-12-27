//! What the lists of the settings offer.
use super::choices::Offered;
use tools::writing::translated_texts::{text, text_with};

pub(super) type Labels = &'static [(&'static str, &'static str)];

pub(super) const OVERCLAIM: Labels = &[
    ("ANY", "e1_tickets_overclaim_any"),
    ("SUPERIOR_OR_EQUAL", "e1_tickets_overclaim_superior"),
];

pub(super) const REMINDER_TARGETS: Labels = &[
    ("TICKET", "e1_tickets_staff_reminder_target_ticket"),
    ("DASHBOARD", "e1_tickets_staff_reminder_target_dashboard"),
    ("CHANNEL", "e1_tickets_staff_reminder_target_channel"),
];

pub(super) const LOAD_MODES: Labels = &[
    ("OFF", "tq_load_off"),
    ("WARN", "tq_load_warn"),
    ("BLOCK", "tq_load_block"),
];

pub(super) const BUTTON_STYLES: Labels = &[
    ("PRIMARY", "e1_tickets_style_primary"),
    ("SECONDARY", "e1_tickets_style_secondary"),
    ("SUCCESS", "e1_tickets_style_success"),
    ("DANGER", "e1_tickets_style_danger"),
];

pub(super) const MODES: Labels = &[
    ("", "e1_tickets_mode_default"),
    ("CHANNEL", "e1_tickets_mode_channel_opt"),
    ("DM", "e1_tickets_mode_dm_opt"),
    ("THREAD", "e1_tickets_mode_thread_opt"),
];

pub(super) const ANSWER_STYLES: Labels = &[
    ("SHORT", "e1_tickets_answer_short"),
    ("PARAGRAPH", "e1_tickets_answer_paragraph"),
    ("SELECT", "e1_tickets_answer_select"),
    ("RADIO", "e1_tickets_answer_radio"),
    ("FILE", "e1_tickets_answer_file"),
];

pub(super) const KIND_TABS: Labels = &[
    ("general", "tkc2_type_tab_general"),
    ("access", "tkc2_type_tab_access"),
    ("message", "tkc2_type_tab_message"),
    ("form", "tkc2_type_tab_form"),
    ("rules", "tkc2_type_tab_rules"),
];

pub(super) const OUT_OF_HOURS_MODES: Labels =
    &[("NOTICE", "tkh_mode_notice"), ("BLOCK", "tkh_mode_block")];

pub(super) const TRANSCRIPT_ENDS: Labels =
    &[("DELETION", "tkt_end_deletion"), ("CLOSE", "tkt_end_close")];

pub(super) fn embed_types() -> Vec<Offered> {
    vec![
        Offered {
            value: "BUTTONS",
            label: text("e1_tickets_interaction_buttons"),
            title: text("e1_tickets_interaction_buttons_desc"),
        },
        Offered {
            value: "DROPDOWN",
            label: text("e1_tickets_interaction_dropdown"),
            title: text("e1_tickets_interaction_dropdown_desc"),
        },
    ]
}

/// How many of the staff accept a ticket before it opens.
pub(super) fn approvals() -> Vec<Offered> {
    ["1", "2", "3"]
        .into_iter()
        .map(|count| Offered {
            value: count,
            label: match count {
                "1" => text("tkap_option_one"),
                _ => text_with("tkap_option_n", &[("count", count)]),
            },
            title: String::new(),
        })
        .collect()
}
