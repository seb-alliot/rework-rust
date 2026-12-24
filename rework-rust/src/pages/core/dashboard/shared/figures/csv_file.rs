//! A list exported for a spreadsheet.
use runique::{axum::http::header, prelude::*};

pub struct CsvFile(String);

impl CsvFile {
    pub fn with_titles<'a>(titles: impl Iterator<Item = &'a str>) -> Self {
        // The mark tells spreadsheets that the file is in UTF-8.
        let mut file = Self(String::from('\u{feff}'));
        file.add(titles);
        file
    }

    /// A spreadsheet runs a cell that starts like a formula, and a member picks
    /// their name: such a text is prefixed.
    pub fn add<'a>(&mut self, cells: impl Iterator<Item = &'a str>) {
        let cells: Vec<String> = cells
            .map(|cell| {
                let is_formula = cell.starts_with(['=', '+', '-', '@', '\t', '\r'])
                    && cell.parse::<f64>().is_err();
                let prefix = if is_formula { "'" } else { "" };
                format!("\"{prefix}{}\"", cell.replace('"', "\"\""))
            })
            .collect();
        self.0.push_str(&cells.join(","));
        self.0.push_str("\r\n");
    }

    /// `name`: of the file, in plain ASCII.
    pub fn download(self, name: &str) -> Response {
        (
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{name}\""),
                ),
                (header::CACHE_CONTROL, "private, no-store".to_string()),
            ],
            self.0,
        )
            .into_response()
    }
}
