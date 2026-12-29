//! A file of the logs: its columns, and the names it can hide.
use runique::chrono::SecondsFormat;
use runique::{
    axum::http::header,
    prelude::{serde_json::Value, *},
};

use super::{
    activity_strip::{Field, hidden_fields},
    address::Address,
    aliases::Aliases,
    entries::LogEntry,
    server_names::ServerNames,
};
use base_writing::journal_texts::translated;
use tools::{
    figures::csv_file::CsvFile,
    writing::translated_texts::{decimal, number, text, text_with},
};

/// The most lines of a file.
pub const MOST_LINES: u64 = 5000;
/// The lines the size of the file is worked out from.
pub const SAMPLE: u64 = 200;
const KILOBYTE: f64 = 1024.0;

/// With their label, and whether they are picked at first.
const COLUMNS: [(&str, &str, bool); 7] = [
    ("date", "lgj_col_date", true),
    ("who", "lgj_col_who", true),
    ("action", "lgj_col_action", true),
    ("module", "lgj_col_module", true),
    ("channel", "lgj_col_channel", false),
    ("detail", "lgj_col_detail", true),
    ("sensitive", "lgj_col_sensitive", false),
];

/// What the file holds.
pub struct FileChoices {
    pub is_json: bool,
    /// The whole period, without the filters.
    pub is_whole: bool,
    is_pseudonymized: bool,
    columns: Vec<(&'static str, &'static str)>,
}

/// As `log_export` of `components/logs/export_settings.html` takes it.
#[derive(Serialize)]
pub struct ExportWindow {
    pub address: String,
    pub summary_address: String,
    pub state: Vec<Field>,
    scopes: [Scope; 2],
    columns: Vec<ShownColumn>,
    footer: Footer,
}

#[derive(Serialize)]
struct Scope {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct ShownColumn {
    name: &'static str,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
pub struct Footer {
    summary: String,
    is_empty: bool,
}

impl FileChoices {
    /// What the window picks at first.
    pub fn usual() -> Self {
        let picked = COLUMNS.iter().filter(|(.., is_on)| *is_on);
        Self {
            is_json: false,
            is_whole: false,
            is_pseudonymized: false,
            columns: picked.map(|(name, label, _)| (*name, *label)).collect(),
        }
    }

    pub fn asked(sent: &[(String, String)]) -> Self {
        let is = |name: &str, value: &str| {
            sent.iter()
                .any(|(sent, given)| sent == name && given == value)
        };
        let picked = COLUMNS.iter().filter(|(name, ..)| is("columns", name));
        Self {
            is_json: is("format", "json"),
            is_whole: is("scope", "all"),
            is_pseudonymized: is("pseudonymize", "on"),
            columns: picked.map(|(name, label, _)| (*name, *label)).collect(),
        }
    }

    /// As the address of the file writes them.
    pub fn fields(&self) -> Vec<(&'static str, &'static str)> {
        let mut fields = vec![("format", "csv"), ("scope", "view")];
        fields.extend(self.columns.iter().map(|(name, _)| ("columns", *name)));
        fields
    }

    fn cells(&self, entry: &LogEntry, names: &ServerNames, aliases: &Aliases) -> Vec<String> {
        let target = entry.target.as_ref();
        self.columns
            .iter()
            .map(|(name, _)| match *name {
                "date" => entry.at.to_rfc3339_opts(SecondsFormat::Millis, true),
                "who" => aliases.of(entry),
                "action" => aliases.hide_in(match target {
                    Some(target) => format!("{} {}", translated(&entry.verb), target.name),
                    None => translated(&entry.verb),
                }),
                "module" => translated(&entry.module),
                "channel" => names
                    .channel(entry.channel_id.as_deref())
                    .unwrap_or_default(),
                "detail" => aliases.hide_in(entry.detail(&names.names)),
                _ if entry.is_sensitive => text("common_yes"),
                _ => text("common_no"),
            })
            .collect()
    }

    fn aliases_among(&self, entries: &[LogEntry]) -> Aliases {
        if self.is_pseudonymized {
            Aliases::among(entries)
        } else {
            Aliases::default()
        }
    }

    fn titles(&self) -> Vec<String> {
        self.columns.iter().map(|(_, label)| text(label)).collect()
    }

    fn records(&self, entries: &[LogEntry], names: &ServerNames) -> Value {
        let (titles, aliases) = (self.titles(), self.aliases_among(entries));
        let records = entries.iter().map(|entry| {
            let cells = self.cells(entry, names, &aliases).into_iter();
            let cells = cells.map(Value::String);
            Value::Object(titles.iter().cloned().zip(cells).collect())
        });
        Value::Array(records.collect())
    }

    pub fn file(&self, entries: &[LogEntry], names: &ServerNames, source: &str) -> Response {
        if self.is_json {
            let records = self.records(entries, names);
            let written = serde_json::to_string_pretty(&records).unwrap_or_default();
            let name = format!("attachment; filename=\"journaux_{source}.json\"");
            return (
                [
                    (
                        header::CONTENT_TYPE,
                        "application/json; charset=utf-8".to_string(),
                    ),
                    (header::CONTENT_DISPOSITION, name),
                    (header::CACHE_CONTROL, "private, no-store".to_string()),
                ],
                written,
            )
                .into_response();
        }
        let aliases = self.aliases_among(entries);
        let mut file = CsvFile::with_titles(self.titles().iter().map(String::as_str));
        for entry in entries {
            let cells = self.cells(entry, names, &aliases);
            file.add(cells.iter().map(String::as_str));
        }
        file.download(&format!("journaux_{source}.csv"))
    }

    /// `total`: how many lines the file has, `sample` being the first ones.
    pub fn footer(&self, sample: &[LogEntry], total: u64, names: &ServerNames) -> Footer {
        let total = total.min(MOST_LINES);
        let written = if self.is_json {
            self.records(sample, names).to_string().len()
        } else {
            let aliases = self.aliases_among(sample);
            let rows = sample
                .iter()
                .map(|entry| self.cells(entry, names, &aliases));
            let rows = rows.chain([self.titles()]);
            rows.map(|cells| cells.join(",").len() + 1).sum()
        };
        let by_line = written as f64 / sample.len().max(1) as f64;
        let bytes = if sample.is_empty() {
            0.0
        } else {
            by_line * total as f64
        };
        let lines = i64::try_from(total).unwrap_or(i64::MAX);
        Footer {
            summary: text_with(
                "lgj_export_summary",
                &[
                    ("rows", &number(lines)),
                    ("cols", &self.columns.len().to_string()),
                    ("size", &size_name(bytes)),
                ],
            ),
            is_empty: total == 0 || self.columns.is_empty(),
        }
    }
}

fn size_name(bytes: f64) -> String {
    if bytes < KILOBYTE {
        format!("{bytes:.0} o")
    } else if bytes < KILOBYTE * KILOBYTE {
        format!("{} Ko", decimal((bytes / KILOBYTE).max(1.0), 1))
    } else {
        format!("{} Mo", decimal(bytes / KILOBYTE / KILOBYTE, 1))
    }
}

impl ExportWindow {
    /// `shown` and `whole`: how many lines each of the two choices has.
    pub fn of(
        address: &Address,
        paths: (String, String),
        (shown, whole): (u64, u64),
        sample: &[LogEntry],
        names: &ServerNames,
    ) -> Self {
        let count = |total: u64| number(i64::try_from(total).unwrap_or(i64::MAX));
        let choices = FileChoices::usual();
        Self {
            address: paths.0,
            summary_address: paths.1,
            state: hidden_fields(address.fields(), &[]),
            scopes: [
                Scope {
                    value: "view",
                    label: text_with("lgj_export_view", &[("n", &count(shown))]),
                },
                Scope {
                    value: "all",
                    label: text_with("lgj_export_all", &[("n", &count(whole))]),
                },
            ],
            columns: COLUMNS
                .iter()
                .map(|(name, label, is_on)| ShownColumn {
                    name,
                    label: text(label),
                    is_on: *is_on,
                })
                .collect(),
            footer: choices.footer(sample, shown, names),
        }
    }
}
