//! The kinds of tickets, their profiles and the questions they ask.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    Settings,
    choices::{Lists, is_gone, picked_choices, string, strings},
    questions::Question,
};
use base::common::security::crypto::{hex, random_bytes};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// A line of the profiles the staff answers under.
#[derive(Serialize)]
pub struct Profile {
    /// Its number among the lines of the form.
    pub(super) at: usize,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) avatar_url: String,
}

/// A kind of ticket, its own button of the panel.
#[derive(Serialize)]
pub struct Kind {
    /// Its number among the lines of the form.
    at: usize,
    /// Just asked for: its window opens.
    is_new: bool,
    values: Map<String, Value>,
    picks: HashMap<&'static str, Vec<Choice>>,
    missing: Vec<&'static str>,
    questions: Vec<Question>,
}

/// As the bot keeps them; without any, one made of the former settings.
pub(super) fn kinds_of(
    config: &Map<String, Value>,
    lists: &Lists,
    staff_categories: Option<&[Choice]>,
) -> Vec<Kind> {
    let saved: Vec<&Map<String, Value>> = config
        .get("ticketTypes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .collect();
    if saved.is_empty() {
        let mut former = Map::new();
        for (from, to) in [
            ("ticketTypeId", "id"),
            ("ticketEmbedButtonText", "label"),
            ("ticketEmbedDesc", "description"),
            ("ticketCategoryId", "categoryId"),
        ] {
            former.insert(to.into(), Value::from(string(config, from)));
        }
        return vec![Kind::of(0, &former, lists, staff_categories)];
    }
    saved
        .into_iter()
        .enumerate()
        .map(|(at, kind)| Kind::of(at, kind, lists, staff_categories))
        .collect()
}

fn cut_label(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
}

/// What a kind or a profile is known by, for one that has none yet.
pub(super) fn new_id<const N: usize>() -> String {
    random_bytes::<N>().map_or_else(String::new, |bytes| hex(&bytes))
}

impl Settings {
    /// The line `at` of the kinds, as `saved` in it.
    pub fn kind_at(&self, at: usize, saved: &Map<String, Value>) -> Kind {
        let lists = Lists {
            channels: Some(&self.channels),
            categories: Some(&self.categories),
            roles: Some(&self.roles),
        };
        let staff = self.staff_server.as_ref();
        let staff_categories = staff.map(|server| server.categories.as_slice());
        Kind::of(at, saved, &lists, staff_categories)
    }

    /// One more, the `place`th, in the category `category_id` of the settings.
    pub fn new_kind(&self, at: usize, place: usize, category_id: &str) -> Kind {
        let label = text_with(
            "e1_tickets_default_ticket_label",
            &[("index", &place.to_string())],
        );
        let mut saved = Map::new();
        saved.insert("label".into(), Value::from(label));
        saved.insert("categoryId".into(), Value::from(category_id));
        Kind {
            is_new: true,
            ..self.kind_at(at, &saved)
        }
    }

    /// The same kind as `sent`, under a name that says so.
    pub fn copy_of(&self, at: usize, mut sent: Map<String, Value>) -> Kind {
        let suffix = text("tkc2_type_copy_suffix");
        let label = format!("{} {suffix}", string(&sent, "label"));
        sent.insert("label".into(), Value::from(cut_label(label.trim(), 80)));
        sent.remove("id");
        self.kind_at(at, &sent)
    }
}

impl Profile {
    pub fn new(at: usize) -> Self {
        Self {
            at,
            id: new_id::<6>(),
            name: String::new(),
            avatar_url: String::new(),
        }
    }
}

impl Kind {
    pub(super) fn of(
        at: usize,
        saved: &Map<String, Value>,
        lists: &Lists,
        staff_categories: Option<&[Choice]>,
    ) -> Self {
        let own = |name: &str| string(saved, name);
        let trimmed = |name: &str| own(name).trim().to_string();
        let mut values = Map::new();
        let mut put = |name: &str, value: Value| {
            values.insert(name.into(), value);
        };
        let id = trimmed("id");
        put(
            "id",
            Value::from(if id.is_empty() { new_id::<16>() } else { id }),
        );
        let label = trimmed("label");
        put(
            "label",
            Value::from(if label.is_empty() {
                text_with(
                    "e1_tickets_default_ticket_label",
                    &[("index", &(at + 1).to_string())],
                )
            } else {
                cut_label(&label, 80)
            }),
        );
        put(
            "description",
            Value::from(cut_label(&trimmed("description"), 200)),
        );
        let emoji = trimmed("emoji");
        put(
            "emoji",
            Value::from(if emoji.is_empty() {
                "📩".to_string()
            } else {
                cut_label(&emoji, 64)
            }),
        );
        for name in [
            "welcomeTitle",
            "welcomeDesc",
            "embedColor",
            "embedThumbnail",
            "embedImage",
            "embedFooter",
            "panelTitle",
            "panelDesc",
        ] {
            put(name, Value::from(own(name)));
        }
        let style = own("buttonStyle");
        put(
            "buttonStyle",
            Value::from(
                if ["SECONDARY", "SUCCESS", "DANGER"].contains(&style.as_str()) {
                    style
                } else {
                    "PRIMARY".to_string()
                },
            ),
        );
        let mode = own("mode");
        put(
            "mode",
            Value::from(if ["CHANNEL", "DM", "THREAD"].contains(&mode.as_str()) {
                mode
            } else {
                String::new()
            }),
        );
        for name in ["anonymous", "staffServerRelay", "staffServerChannel"] {
            put(
                name,
                Value::from(saved.get(name) == Some(&Value::Bool(true))),
            );
        }
        put(
            "formEnabled",
            Value::from(
                saved
                    .get("formEnabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            ),
        );
        // Sent as JSON: `null` follows the server.
        for name in ["lockUntilClaim", "requireApproval"] {
            let shown = match saved.get(name) {
                Some(Value::Bool(true)) => "true",
                Some(Value::Bool(false)) => "false",
                _ => "null",
            };
            put(name, Value::from(shown));
        }
        for name in [
            "quotaOpenMax",
            "quotaCooldownMinutes",
            "quotaPeriodMax",
            "quotaReopenMax",
        ] {
            let shown = saved
                .get(name)
                .and_then(Value::as_f64)
                .map(|number| number.to_string())
                .unwrap_or_default();
            put(name, Value::from(shown));
        }
        let mut picks = HashMap::new();
        let mut missing = Vec::new();
        for (name, list) in [
            ("categoryId", lists.categories),
            ("panelChannelId", lists.channels),
            ("staffServerCategoryId", staff_categories),
        ] {
            let id = own(name);
            if is_gone(&id, list) {
                missing.push(name);
            }
            picks.insert(name, picked_choices(std::slice::from_ref(&id), list));
            values.insert(name.into(), Value::from(id));
        }
        let mut staff = strings(saved, "staffRoleIds");
        if staff.is_empty() && !own("staffRoleId").is_empty() {
            staff.push(own("staffRoleId"));
        }
        picks.insert("staffRoleIds", picked_choices(&staff, lists.roles));
        values.insert("staffRoleIds".into(), Value::from(staff));
        for name in ["supervisorRoleIds", "pingRoleIds", "openerRoleIds"] {
            let ids = strings(saved, name);
            picks.insert(name, picked_choices(&ids, lists.roles));
            values.insert(name.into(), Value::from(ids));
        }
        let questions = saved
            .get("formCustomFields")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_object)
            .enumerate()
            .map(|(number, field)| {
                let id = string(field, "id").trim().to_string();
                let style = string(field, "style");
                Question {
                    at: number,
                    // An empty one would be twice in the form of Discord, which
                    // then refuses it whole.
                    id: if id.is_empty() {
                        format!("field_{}_{}", at + 1, number + 1)
                    } else {
                        id
                    },
                    label: string(field, "label"),
                    placeholder: string(field, "placeholder"),
                    style: if style.is_empty() {
                        "SHORT".to_string()
                    } else {
                        style
                    },
                    required: field.get("required") != Some(&Value::Bool(false)),
                    choices: strings(field, "choices").join(", "),
                }
            })
            .collect();
        Self {
            at,
            is_new: false,
            values,
            picks,
            missing,
            questions,
        }
    }
}
