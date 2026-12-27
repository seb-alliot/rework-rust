//! `POST /dashboard/{guild_id}/security/filters/servers`: what comes from other
//! servers, and the files, that the bot removes from the messages
//! (`pages::dashboard::security::server_filters`).
use runique::prelude::{serde_json::json, *};

use super::file_lists::{extensions_in, families};
use entities_protection::raid_protection_config;
use form_shared::{dashboard_text as text, leave_labels_to_page};

// Only the columns the page shows: one sent empty would be emptied. Its three
// lists have fields of their own.
#[form(
    schema = raid_protection_config,
    fields = [
        other_invites_mode, other_friend_invites, other_forwards_mode, other_tags_mode,
        other_sanction, other_duration_min, file_filter_mode, file_reject_corrupted,
        file_sanction, file_duration_min
    ]
)]
pub struct ServerFilters;

/// The values the bot takes, with their label: a text, or what is written the
/// same in every language.
type Labels = [(&'static str, &'static str)];

const SERVER_MODES: &Labels = &[
    ("OFF", "common_disabled"),
    ("BLACKLIST", "sff_mode_blacklist"),
    ("WHITELIST", "sff_mode_whitelist"),
];
const FILE_MODES: &Labels = &[
    ("OFF", "common_disabled"),
    ("BLACKLIST", "sff_file_mode_blacklist"),
    ("WHITELIST", "sff_file_mode_whitelist"),
];
const FRIEND_INVITES: &Labels = &[
    ("FOLLOW", "sff_follow_list"),
    ("ALLOW", "sff_always_allowed"),
    ("BLOCK", "sff_always_deleted"),
];
const SANCTIONS: &Labels = &[
    ("DELETE", "sff_sanction_delete"),
    ("WARN", "arx_sanction_warn"),
    ("TIMEOUT", "Timeout"),
    ("JAIL", "arx_jail_title"),
    ("KICK", "arx_sanction_kick"),
    ("BAN", "arx_sanction_ban"),
];
const DURATIONS: &Labels = &[
    ("10", "10 minutes"),
    ("60", "arx_duration_1h"),
    ("1440", "arx_duration_1d"),
    ("10080", "arx_duration_7d"),
];
const LISTS: [(&str, &Labels); 7] = [
    ("other_invites_mode", SERVER_MODES),
    ("other_friend_invites", FRIEND_INVITES),
    ("other_forwards_mode", SERVER_MODES),
    ("other_tags_mode", SERVER_MODES),
    ("other_sanction", SANCTIONS),
    ("file_filter_mode", FILE_MODES),
    ("file_sanction", SANCTIONS),
];
/// The lists explained under them.
const EXPLAINED: [&str; 6] = [
    "other_invites_mode",
    "other_forwards_mode",
    "other_tags_mode",
    "other_sanction",
    "file_filter_mode",
    "file_sanction",
];

fn choices(labels: &Labels) -> Vec<(String, String)> {
    let written = |label: &str| {
        if label.contains('_') {
            text(label)
        } else {
            label.to_string()
        }
    };
    labels
        .iter()
        .map(|(value, label)| ((*value).to_string(), written(label)))
        .collect()
}

impl ServerFilters {
    pub const NAME: &'static str = "server_filters";
    /// The ids of the servers still in the list.
    pub const SERVERS: &'static str = "listed_servers";
    pub const GROUPS: &'static str = "chosen_groups";
    pub const EXTENSIONS: &'static str = "own_extensions";
    /// What the banner of a filter that is off sends with the form: the filter to
    /// turn on, `OF_SERVERS` or `OF_FILES`.
    pub const TURNED_ON: &'static str = "turned_on";
    pub const OF_SERVERS: &'static str = "servers";
    pub const OF_FILES: &'static str = "files";

    /// Completes the form with what `row` holds, after `from_model` and before
    /// `try_form`. Gives the servers of the list, without those taken out of it:
    /// nothing is added there.
    pub fn complete(&mut self, row: &raid_protection_config::Model) -> Vec<String> {
        for (name, saved) in [
            ("other_duration_min", row.other_duration_min),
            ("file_duration_min", row.file_duration_min),
        ] {
            self.offer_duration(name, saved);
        }
        let mut servers = row.other_servers.clone().unwrap_or_default();
        if self.is_submitted() {
            let kept = self.form.fields()[Self::SERVERS].value().to_string();
            let kept: HashSet<&str> = kept.split(',').collect();
            servers.retain(|entry| entry.split('|').next().is_some_and(|id| kept.contains(id)));
        } else {
            let list = |saved: &Option<Vec<String>>, mark: &str| {
                saved.as_deref().unwrap_or_default().join(mark)
            };
            self.add_value(Self::GROUPS, &list(&row.file_groups, ","));
            self.add_value(Self::EXTENSIONS, &list(&row.file_extensions, ", "));
        }
        self.add_value("other_servers", &json!(servers).to_string());
        servers
    }

    /// Turns on the filter `asked`, with its usual setting, over what was sent. After
    /// [`Self::complete`], before `try_form`.
    pub fn turn_on(&mut self, asked: &str) {
        match asked {
            Self::OF_SERVERS => {
                self.add_value("other_invites_mode", "WHITELIST");
            }
            Self::OF_FILES => {
                self.add_value("file_filter_mode", "BLACKLIST");
                if self.form.fields()[Self::GROUPS].value().is_empty() {
                    self.add_value(Self::GROUPS, "EXECUTABLES");
                }
            }
            _ => {}
        }
    }

    /// A saved duration that isn't offered stays the picked one: saving another
    /// setting would change it.
    fn offer_duration(&mut self, name: &str, saved: Option<i32>) {
        let mut durations = choices(DURATIONS);
        let value = saved.map(|minutes| minutes.to_string()).unwrap_or_default();
        if !durations.iter().any(|(offered, _)| *offered == value) {
            let label =
                saved.map_or_else(|| "-".to_string(), |minutes| format!("{minutes} minutes"));
            durations.insert(0, (value, label));
        }
        let form = self.forms_mut();
        form.field_choices(name, &text("arx_vision_duration"), durations);
    }
}

#[async_trait]
impl RuniqueForm for ServerFilters {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        for (name, labels) in LISTS {
            form.field_choices(name, "", choices(labels));
            form.field_required(name, false);
        }
        for name in EXPLAINED {
            let hint = format!("id_{}-{name}-help", Self::NAME);
            form.field_attr(name, "aria-describedby", &hint);
        }
        form.field_label("other_friend_invites", &text("sff_friend_invites"));
        form.field_required("file_reject_corrupted", false)
            .field_attr(
                "file_reject_corrupted",
                "aria-label",
                &text("sff_disguised"),
            );

        form.field(&TextField::text(Self::SERVERS));
        form.field(&families(Self::GROUPS));
        form.field(&TextField::text(Self::EXTENSIONS));
        form.field_label(Self::EXTENSIONS, &text("sff_extra_ext"))
            .field_placeholder(Self::EXTENSIONS, "exe, msi");
    }

    /// The lists are columns, not fields: `save` writes them from here.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let groups = self.cleaned_enums::<String>(Self::GROUPS);
        self.add_value("file_groups", &json!(groups).to_string());
        let extensions = self.cleaned::<String>(Self::EXTENSIONS).unwrap_or_default();
        let extensions = extensions_in(&extensions);
        self.add_value(Self::EXTENSIONS, &extensions.join(", "));
        self.add_value("file_extensions", &json!(extensions).to_string());
        Ok(())
    }
}
