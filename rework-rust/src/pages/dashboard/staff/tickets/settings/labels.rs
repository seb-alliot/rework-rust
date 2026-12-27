//! What the lists of the settings offer.
use runique::prelude::*;

use super::choices::{Offered, options};
use tools::writing::translated_texts::{text, text_with};

/// The choices of each list.
#[derive(Serialize)]
pub(super) struct Offers {
    overclaim: Vec<Offered>,
    reminder_targets: Vec<Offered>,
    load_modes: Vec<Offered>,
    embed_types: Vec<Offered>,
    button_styles: Vec<Offered>,
    modes: Vec<Offered>,
    answer_styles: Vec<Offered>,
    kind_tabs: Vec<Offered>,
    approvals: Vec<Offered>,
    out_of_hours_modes: Vec<Offered>,
    transcript_ends: Vec<Offered>,
}

impl Offers {
    pub(super) fn all() -> Self {
        Self {
            overclaim: options(OVERCLAIM),
            reminder_targets: options(REMINDER_TARGETS),
            load_modes: options(LOAD_MODES),
            embed_types: embed_types(),
            button_styles: options(BUTTON_STYLES),
            modes: options(MODES),
            answer_styles: options(ANSWER_STYLES),
            kind_tabs: options(KIND_TABS),
            approvals: approvals(),
            out_of_hours_modes: options(OUT_OF_HOURS_MODES),
            transcript_ends: options(TRANSCRIPT_ENDS),
        }
    }
}

type Labels = &'static [(&'static str, &'static str)];

const OVERCLAIM: Labels = &[
    ("ANY", "e1_tickets_overclaim_any"),
    ("SUPERIOR_OR_EQUAL", "e1_tickets_overclaim_superior"),
];

const REMINDER_TARGETS: Labels = &[
    ("TICKET", "e1_tickets_staff_reminder_target_ticket"),
    ("DASHBOARD", "e1_tickets_staff_reminder_target_dashboard"),
    ("CHANNEL", "e1_tickets_staff_reminder_target_channel"),
];

const LOAD_MODES: Labels = &[
    ("OFF", "tq_load_off"),
    ("WARN", "tq_load_warn"),
    ("BLOCK", "tq_load_block"),
];

const BUTTON_STYLES: Labels = &[
    ("PRIMARY", "e1_tickets_style_primary"),
    ("SECONDARY", "e1_tickets_style_secondary"),
    ("SUCCESS", "e1_tickets_style_success"),
    ("DANGER", "e1_tickets_style_danger"),
];

const MODES: Labels = &[
    ("", "e1_tickets_mode_default"),
    ("CHANNEL", "e1_tickets_mode_channel_opt"),
    ("DM", "e1_tickets_mode_dm_opt"),
    ("THREAD", "e1_tickets_mode_thread_opt"),
];

const ANSWER_STYLES: Labels = &[
    ("SHORT", "e1_tickets_answer_short"),
    ("PARAGRAPH", "e1_tickets_answer_paragraph"),
    ("SELECT", "e1_tickets_answer_select"),
    ("RADIO", "e1_tickets_answer_radio"),
    ("FILE", "e1_tickets_answer_file"),
];

const KIND_TABS: Labels = &[
    ("general", "tkc2_type_tab_general"),
    ("access", "tkc2_type_tab_access"),
    ("message", "tkc2_type_tab_message"),
    ("form", "tkc2_type_tab_form"),
    ("rules", "tkc2_type_tab_rules"),
];

const OUT_OF_HOURS_MODES: Labels = &[("NOTICE", "tkh_mode_notice"), ("BLOCK", "tkh_mode_block")];

const TRANSCRIPT_ENDS: Labels = &[("DELETION", "tkt_end_deletion"), ("CLOSE", "tkt_end_close")];

fn embed_types() -> Vec<Offered> {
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
fn approvals() -> Vec<Offered> {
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
