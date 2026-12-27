//! The spreadsheet of the chart.
use std::collections::BTreeMap;

use runique::prelude::Serialize;

use super::schema::{Schema, in_order, ranks_of};
use tools::writing::translated_texts::text;

const COLUMNS: [&str; 5] = [
    "sm_org_col_pole",
    "sm_org_col_parent",
    "sm_org_col_grade",
    "sm_org_col_member",
    "sm_org_col_id",
];

/// The columns of a row go by the order of their names.
#[derive(Serialize)]
pub(super) struct Export {
    rows: Vec<BTreeMap<String, String>>,
    file: String,
    sheet: String,
}

impl Export {
    /// A row a person and a pole; empty grades stay in the file.
    pub(super) fn of(schema: &Schema) -> Self {
        let columns = COLUMNS.map(text);
        let no_grade = text("sm_org_no_grade");
        let poles = in_order(schema);
        let mut rows = Vec::new();
        for pole in &poles {
            let parent = poles
                .iter()
                .find(|each| Some(&each.id) == pole.parent_hierarchy_id.as_ref())
                .map_or("", |each| each.name.as_str());
            for rank in ranks_of(pole) {
                let grade = rank.grade.map_or(&no_grade, |grade| &grade.name);
                let row = |member: &str, id: &str| {
                    let cells = [&pole.name, parent, grade, member, id].map(str::to_string);
                    columns.iter().cloned().zip(cells).collect()
                };
                if rank.members.is_empty() {
                    rows.push(row("", ""));
                }
                for member in &rank.members {
                    rows.push(row(&member.name(), &member.user_id));
                }
            }
        }
        Self {
            rows,
            file: text("sm_org_export_file"),
            sheet: text("sm_tab_org"),
        }
    }
}
