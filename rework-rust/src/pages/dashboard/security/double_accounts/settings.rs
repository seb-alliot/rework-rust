//! The roles of the workflow and the automatic detection, in the row of the
//! module (`/notifications/features`). Its switch is the module's own, in the
//! menu: this row only takes its settings.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_core::notifications::feature_settings;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// `/notifications/features`.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    features: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feature {
    feature_key: String,
    metadata: Option<Metadata>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    validation_role_id: Option<String>,
    sanction_role_id: Option<String>,
    ds_role_id: Option<String>,
    auto_detection_enabled: Option<bool>,
    linked_sanctions: Option<Value>,
}

/// The sanctions copied to the linked accounts, with their label.
const COPIED: [(&str, &str); 6] = [
    ("BAN", "da_ls_type_ban"),
    ("KICK", "da_ls_type_kick"),
    ("TIMEOUT", "da_ls_type_timeout"),
    ("JAIL", "da_ls_type_jail"),
    ("SOFTBAN", "da_ls_type_softban"),
    ("WARN", "da_ls_type_warn"),
];

/// What marks the switch of a copied sanction in the form.
const COPIES: &str = "propagate_";

/// The other switches: their name in the form and in the settings.
const BEHAVIOURS: [(&str, &str); 4] = [
    ("trap_mode", "trapMode"),
    ("sanction_on_join", "sanctionOnJoin"),
    ("one_account_per_person", "oneAccountPerPerson"),
    ("auto_link_strong_signals", "autoLinkStrongSignals"),
];

/// What a sanction does to the other accounts of the member, as `linked_sanctions`
/// of `components/security/linked_sanctions.html` takes it.
#[derive(Serialize)]
struct LinkedSanctions {
    propagate: Vec<Copied>,
    trap_mode: bool,
    sanction_on_join: bool,
    one_account_per_person: bool,
    auto_link_strong_signals: bool,
}

#[derive(Serialize)]
struct Copied {
    name: String,
    label: String,
    is_on: bool,
}

impl LinkedSanctions {
    /// The usual value stands for what isn't a yes or a no, as for the bot.
    fn of(saved: &Value) -> Self {
        let is_on = |saved: &Value, name: &str, usual| {
            let saved = saved.get(name).and_then(Value::as_bool);
            saved.unwrap_or(usual)
        };
        let copied = |(kind, label): (&str, &str)| Copied {
            name: format!("{COPIES}{kind}"),
            label: text(label),
            is_on: is_on(&saved["propagate"], kind, true),
        };
        Self {
            propagate: COPIED.map(copied).into(),
            trap_mode: is_on(saved, "trapMode", false),
            sanction_on_join: is_on(saved, "sanctionOnJoin", true),
            one_account_per_person: is_on(saved, "oneAccountPerPerson", false),
            auto_link_strong_signals: is_on(saved, "autoLinkStrongSignals", true),
        }
    }
}

/// The names of those switches in the form.
pub fn linked_sanction_switches() -> impl Iterator<Item = String> {
    let copied = COPIED.iter().map(|(kind, _)| format!("{COPIES}{kind}"));
    copied.chain(BEHAVIOURS.iter().map(|(sent, _)| (*sent).to_string()))
}

/// Puts those switches of `settings` together under `linkedSanctions`, where the bot
/// reads them.
pub fn gather_linked_sanctions(settings: &mut Map<String, Value>) {
    let mut taken = |name: &str| settings.remove(name).unwrap_or(Value::Bool(false));
    let propagate: Map<String, Value> = COPIED
        .iter()
        .map(|(kind, _)| ((*kind).to_string(), taken(&format!("{COPIES}{kind}"))))
        .collect();
    let mut linked: Map<String, Value> = BEHAVIOURS
        .iter()
        .map(|(sent, name)| ((*name).to_string(), taken(sent)))
        .collect();
    linked.insert("propagate".to_string(), Value::Object(propagate));
    settings.insert("linkedSanctions".to_string(), Value::Object(linked));
}

#[derive(Serialize)]
pub struct Settings {
    roles: Vec<Choice>,
    validation_role: String,
    sanction_role: String,
    ds_role: String,
    auto_detection: bool,
    linked_sanctions: LinkedSanctions,
    /// Asked before a scan draws the tab again, once it has edits.
    unsaved: String,
}

impl Settings {
    /// `None` when the bot doesn't answer, or has no row for the module.
    pub async fn ask(visit: &Visit) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(feature_settings::read(visit.engine(), visit.member.clone())),
            server_choices::roles(visit),
        );
        let feature = answer?
            .features
            .into_iter()
            .find(|feature| feature.feature_key == "double_accounts")?;
        let metadata = feature.metadata.unwrap_or_default();
        let saved = [
            &metadata.validation_role_id,
            &metadata.sanction_role_id,
            &metadata.ds_role_id,
        ];
        Some(Self {
            roles: with_missing_choices(roles.unwrap_or_default(), &saved, "@"),
            validation_role: metadata.validation_role_id.clone().unwrap_or_default(),
            sanction_role: metadata.sanction_role_id.clone().unwrap_or_default(),
            ds_role: metadata.ds_role_id.clone().unwrap_or_default(),
            auto_detection: metadata.auto_detection_enabled.unwrap_or(true),
            linked_sanctions: LinkedSanctions::of(&metadata.linked_sanctions.unwrap_or_default()),
            unsaved: text_with("banner_unsaved_desc", &[("page", &text("da_page_title"))]),
        })
    }
}
