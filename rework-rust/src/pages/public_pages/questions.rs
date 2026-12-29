//! The questions of a form its server wrote, as `components/public/question.html` shows
//! them. The structure is kept as it was written: what is missing is left out.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

/// More steps than a scale can show.
const MOST_STEPS: usize = 100;

/// The look of a form, which `dressForm` of `public_look.js` applies.
pub fn look_of(theme: &Value, structure: &Value, css: Option<&str>) -> String {
    let accent = &structure["headerColor"];
    json!({ "theme": theme, "accent": accent, "css": css }).to_string()
}

#[derive(Serialize)]
pub struct Section {
    title: String,
    description: String,
}

/// Those of `structure`; one without a name when it has none.
pub fn sections_of(structure: &Value) -> Vec<Section> {
    let sections = list(&structure["sections"]).iter().map(|section| Section {
        title: words(&section["title"]),
        description: words(&section["description"]),
    });
    let mut sections: Vec<Section> = sections.collect();
    if sections.is_empty() {
        sections.push(Section {
            title: String::new(),
            description: String::new(),
        });
    }
    sections
}

/// A row or a column of a grid.
#[derive(Serialize)]
struct Line {
    id: String,
    label: String,
}

#[derive(Serialize)]
pub struct Question {
    id: String,
    pub kind: String,
    label: String,
    description: String,
    pub is_required: bool,
    placeholder: String,
    options: Vec<String>,
    rows: Vec<Line>,
    columns: Vec<Line>,
    /// Those of a scale, and what its ends mean.
    steps: Vec<i64>,
    first_step: String,
    last_step: String,
    /// The bounds of a number, empty without any.
    least: String,
    most: String,
    /// `[{"value", "targetSectionIndex"}]`: an answer may lead to another section than
    /// the next one. Empty when none does.
    leads: String,
    /// Already known of the visitor.
    value: String,
    #[serde(skip)]
    section: Option<u64>,
}

/// Those of `structure`, without what is only a title.
pub fn questions_of(structure: &Value) -> Vec<Question> {
    let fields = list(&structure["fields"]).iter();
    fields
        .filter(|field| field["type"] != "section_header")
        .map(Question::of)
        .collect()
}

impl Question {
    fn of(field: &Value) -> Self {
        let bound = |name: &str| match &field["validation"][name] {
            Value::Number(bound) => bound.to_string(),
            Value::String(bound) => bound.clone(),
            _ => String::new(),
        };
        let lines = |name: &str| {
            let lines = list(&field[name]).iter().map(|line| Line {
                id: words(&line["id"]),
                label: words(&line["label"]),
            });
            lines.collect()
        };
        let first = field["scaleMin"].as_i64().unwrap_or(1);
        let last = field["scaleMax"].as_i64().unwrap_or(5);
        Self {
            id: words(&field["id"]),
            kind: words(&field["type"]),
            label: words(&field["label"]),
            description: words(&field["description"]),
            is_required: field["required"] == true,
            placeholder: words(&field["placeholder"]),
            options: list(&field["options"]).iter().map(words).collect(),
            rows: lines("rows"),
            columns: lines("columns"),
            steps: (first..=last).take(MOST_STEPS).collect(),
            first_step: words(&field["scaleMinLabel"]),
            last_step: words(&field["scaleMaxLabel"]),
            least: bound("min"),
            most: bound("max"),
            leads: match list(&field["logic"]) {
                [] => String::new(),
                _ => field["logic"].to_string(),
            },
            value: String::new(),
            section: field["sectionIndex"].as_u64(),
        }
    }

    pub fn is_in(&self, section: usize) -> bool {
        self.section == u64::try_from(section).ok()
    }

    /// Whether it asks for what has the id `id`, or whose label holds one of `labels`.
    pub fn asks_for(&self, id: &str, labels: &[&str]) -> bool {
        let label = self.label.to_lowercase();
        self.id == id || labels.iter().any(|words| label.contains(words))
    }

    /// For a page that only knows some kinds: the others are asked as a text.
    pub fn ask_simply(&mut self) {
        const KNOWN: [&str; 7] = [
            "paragraph",
            "email",
            "number",
            "date",
            "dropdown",
            "multiple_choice",
            "checkboxes",
        ];
        if !KNOWN.contains(&self.kind.as_str()) {
            self.kind = "short_text".to_string();
        }
        self.least.clear();
        self.most.clear();
    }

    pub fn answered(&mut self, value: &str) {
        self.value = value.to_string();
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}
