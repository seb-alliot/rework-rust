//! The rules ready to use.
use runique::prelude::*;

use pages_core::dashboard::shared::writing::translated_texts::text;

/// The lists kept by Kotbo, as `@kotbo/shared` names them.
pub(super) const PRESET_CATEGORIES: [(&str, &str, &str); 4] = [
    (
        "HATE",
        "tam_preset_cat_hate",
        "1488 · 14 · 88 · HH · SS · KKK · AKIA · WPWW",
    ),
    (
        "ANTISEMITISM",
        "tam_preset_cat_antisemitism",
        "ZOG · JQ · 6MWE",
    ),
    (
        "EXTREMISM",
        "tam_preset_cat_extremism",
        "ISIS · ISIL · AWD · NSM · NRM",
    ),
    (
        "POLITICS",
        "tam_preset_cat_politics",
        "RN · LFI · PS · LR · EELV · PCF · REC · NPA · MAGA · GOP",
    ),
];

#[derive(Serialize)]
pub(super) struct Templates {
    pub(super) title: String,
    pub(super) description: String,
    pub(super) list: Vec<Template>,
}

/// One opens the assistant filled (`href`); the others save at once (`applies`, their
/// name).
#[derive(Serialize)]
pub(super) struct Template {
    icon: &'static str,
    title: String,
    description: String,
    href: String,
    pub(super) applies: &'static str,
}

#[derive(Serialize)]
pub(super) struct WaveBlock {
    pub(super) id: String,
    pub(super) text: String,
    pub(super) delete_label: String,
}

#[derive(Serialize)]
pub(super) struct WavePreset {
    pub(super) label: String,
    pub(super) detail: &'static str,
    pub(super) value: &'static str,
    pub(super) active: bool,
}

#[derive(Serialize)]
pub(super) struct Preset {
    pub(super) value: &'static str,
    pub(super) label: String,
    pub(super) tags: &'static str,
    pub(super) ticked: bool,
}

/// The templates: the first four fill the assistant, the others save at once.
pub(super) fn templates(here: &str) -> Vec<Template> {
    let opens = |template: &str| format!("{here}?rule=new&template={template}");
    vec![
        Template {
            icon: "ticket",
            title: text("tam_tpl_soft"),
            description: text("tam_tpl_soft_desc"),
            href: opens("soft"),
            applies: "",
        },
        Template {
            icon: "ban",
            title: text("tam_tpl_ban"),
            description: text("tam_tpl_ban_desc"),
            href: opens("ban"),
            applies: "",
        },
        Template {
            icon: "tag",
            title: text("tam_tpl_text"),
            description: text("tam_tpl_text_desc"),
            href: opens("text"),
            applies: "",
        },
        Template {
            icon: "shield-check",
            title: text("tam_tpl_friends"),
            description: text("tam_tpl_friends_desc"),
            href: opens("friends"),
            applies: "",
        },
        Template {
            icon: "zap",
            title: text("tam_tpl_wave"),
            description: text("tam_tpl_wave_desc"),
            href: String::new(),
            applies: "wave",
        },
        Template {
            icon: "globe",
            title: text("tam_tpl_shared"),
            description: text("tam_tpl_shared_desc"),
            href: String::new(),
            applies: "shared",
        },
        Template {
            icon: "shield",
            title: text("tam_tpl_mine"),
            description: text("tam_tpl_mine_desc"),
            href: String::new(),
            applies: "mine",
        },
        Template {
            icon: "hourglass",
            title: text("tam_tpl_young"),
            description: text("tam_tpl_young_desc"),
            href: String::new(),
            applies: "young",
        },
    ]
}
