//! What an import counted, as its route answers it then as the page says it.
use runique::prelude::*;

use tools::writing::translated_texts::{number, text, text_with};

#[derive(Serialize)]
pub(super) struct Report {
    is_dry: bool,
    title: String,
    imported_label: String,
    imported: String,
    failed: String,
    /// The members who left the server; `None` without any.
    left: Option<String>,
    created: String,
    level_changes: String,
    xp_lowered: String,
    refused_title: String,
    refused: Vec<Refused>,
}

/// `POST /leveling/import`, as its route answers it.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Answer {
    pub(super) pending: bool,
    pub(super) fetched: i64,
    dry_run: bool,
    imported_count: i64,
    failed_count: i64,
    failed_members: Vec<Refused>,
    left_count: i64,
    created_count: i64,
    level_change_count: i64,
    xp_lowered_count: i64,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Refused {
    username: Option<String>,
    display_name: Option<String>,
    reason: String,
}

impl From<Answer> for Report {
    fn from(answer: Answer) -> Self {
        let is_dry = answer.dry_run;
        let failed = number(answer.failed_count);
        Self {
            is_dry,
            title: text(if is_dry {
                "lv_import_result_dry_run"
            } else {
                "lv_import_result"
            }),
            imported_label: text(if is_dry {
                "lv_import_matched"
            } else {
                "lv_success"
            }),
            imported: number(answer.imported_count),
            left: (answer.left_count > 0).then(|| number(answer.left_count)),
            created: number(answer.created_count),
            level_changes: number(answer.level_change_count),
            xp_lowered: number(answer.xp_lowered_count),
            refused_title: text_with("lv_import_failed_title", &[("count", &failed)]),
            failed,
            refused: answer.failed_members,
        }
    }
}
