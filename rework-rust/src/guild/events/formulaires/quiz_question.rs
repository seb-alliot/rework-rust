//! `POST /dashboard/{guild_id}/events/edit/{event_id}/questions`: a question of a
//! quiz, new or changed.
use runique::{http::request::Request as Page, prelude::*};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct QuizQuestion {
    pub form: Forms,
}

const TEXT: &str = "text";
const IMAGE: &str = "image_url";
/// The number of the right option.
const RIGHT: &str = "right_option";
const OPTION: &str = "option_";
/// Beyond, Discord takes no list of choices.
pub const MOST_OPTIONS: usize = 25;

/// What the form holds.
#[derive(Clone)]
pub struct Written {
    pub text: String,
    pub image_url: Option<String>,
    pub options: Vec<String>,
    /// The place of the right one.
    pub right: usize,
}

impl QuizQuestion {
    pub const NAME: &'static str = "quiz_question";

    /// The name of the field of the option `number`.
    pub fn option(number: usize) -> String {
        format!("{OPTION}{number}")
    }

    /// The number of the option sent as `name`.
    pub fn number_in(name: &str) -> Option<usize> {
        name.strip_prefix(OPTION)?.parse().ok()
    }

    /// The question as it was sent: only the options it has are fields.
    pub fn sent(request: &Page) -> Self {
        let mut form = request.form::<Self>(Self::NAME);
        let sent = request.prisme.checked_data().into_iter().flatten();
        let mut options: Vec<(usize, &String)> = sent
            .filter_map(|(name, option)| Some((Self::number_in(name)?, option)))
            .collect();
        options.sort_unstable_by_key(|(number, _)| *number);
        options.truncate(MOST_OPTIONS);
        let right: Option<usize> = form.cleaned::<i64>(RIGHT).and_then(|at| at.try_into().ok());
        let right = options
            .iter()
            .position(|(number, _)| Some(*number) == right);
        let options = options.into_iter().map(|(_, option)| option.clone());
        form.show_options(options.collect(), right.unwrap_or(0));
        form
    }

    pub fn show(&mut self, written: Written) {
        self.add_value(TEXT, &written.text);
        self.add_value(IMAGE, written.image_url.as_deref().unwrap_or_default());
        self.show_options(written.options, written.right);
    }

    fn show_options(&mut self, options: Vec<String>, right: usize) {
        for (at, option) in options.iter().enumerate() {
            let name = Self::option(at);
            self.forms_mut().field(&TextField::plaintext(&name));
            self.add_value(&name, option);
        }
        self.add_value(RIGHT, &right.to_string());
    }

    pub fn written(&self) -> Written {
        let options: Vec<String> = (0..)
            .map_while(|at| self.value(&Self::option(at)))
            .collect();
        let right = self.value(RIGHT).and_then(|at| at.parse().ok());
        Written {
            text: self.value(TEXT).unwrap_or_default(),
            image_url: self.value(IMAGE).filter(|url| !url.is_empty()),
            // A question always has a right answer: the first one for want of it.
            right: right.filter(|at| *at < options.len()).unwrap_or(0),
            options,
        }
    }

    fn value(&self, name: &str) -> Option<String> {
        Some(self.form.fields().get(name)?.value().to_string())
    }
}

impl FormAccess for QuizQuestion {
    impl_form_access!();

    // Drawn by the page: there is one form for each question, whose fields can't
    // all have the same `id`.
    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(TEXT));
        form.field(&TextField::plaintext(IMAGE));
        form.field(&NumericField::integer(RIGHT));
    }
}

impl RuniqueForm for QuizQuestion {}
