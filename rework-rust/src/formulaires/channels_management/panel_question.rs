//! `POST …/auto-thread/panels/{panel_id}/buttons/{button_id}/questions/{question_id}`: a
//! question of the form a button opens; the address names its button. By hand: the bot
//! keeps the questions with their button.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PanelQuestion {
    pub form: Forms,
}

const LABEL: &str = "label";
const HINT: &str = "placeholder";
const STYLE: &str = "style";
const REQUIRED: &str = "required";
const LONGEST: &str = "maxLength";

const LONGEST_LABEL: u32 = 45;
const LONGEST_HINT: u32 = 100;
/// What Discord takes in a field.
pub const LONGEST_ANSWER: i64 = 4000;
const USUAL_LONGEST_ANSWER: i64 = 1000;

impl PanelQuestion {
    pub const NAME: &'static str = "panel_question";

    fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }

    /// The question, as the bot keeps it.
    pub fn body(&self) -> Value {
        json!({
            LABEL: self.text(LABEL),
            HINT: self.text(HINT),
            STYLE: self.text(STYLE),
            REQUIRED: self.cleaned::<bool>(REQUIRED).unwrap_or_default(),
            LONGEST: self.cleaned::<i64>(LONGEST).unwrap_or(USUAL_LONGEST_ANSWER),
        })
    }
}

impl FormAccess for PanelQuestion {
    impl_form_access!();

    // Drawn by the page, once for each question.
    fn register_fields(form: &mut Forms) {
        for (name, longest) in [(LABEL, LONGEST_LABEL), (HINT, LONGEST_HINT)] {
            form.field(&TextField::plaintext(name).max_length(longest, ""));
        }
        if let Some(label) = form.field_mut(LABEL) {
            let why = t("dashboard.tp_err_field_label_required");
            label.set_required(true, Some(&why));
        }
        let styles = ChoiceField::new(STYLE).required();
        form.field(&styles.add_choice("short", "").add_choice("paragraph", ""));
        form.field(&BooleanField::new(REQUIRED).checked_value("on"));
        let longest = NumericField::integer(LONGEST)
            .min_i64(1, "")
            .max_i64(LONGEST_ANSWER, "");
        form.field(&longest);
    }
}

#[async_trait]
impl RuniqueForm for PanelQuestion {}
