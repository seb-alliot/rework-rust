//! `POST /dashboard/{guild_id}/events/edit/{event_id}/questions/import`: the
//! questions of a quiz read from a spreadsheet. The file isn't kept.
use runique::{forms::fields::BinaryField, prelude::*};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct QuestionsFile {
    pub form: Forms,
}

const FILE: &str = "file";
const LARGEST: u64 = 2 * 1024 * 1024;

impl QuestionsFile {
    pub const NAME: &'static str = "questions_file";

    pub fn content(&self) -> String {
        let file = self.cleaned::<Vec<u8>>(FILE).unwrap_or_default();
        let content = String::from_utf8_lossy(&file);
        content.trim_start_matches('\u{feff}').to_string()
    }
}

impl FormAccess for QuestionsFile {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&BinaryField::new(FILE).required().max_size(LARGEST));
    }
}

impl RuniqueForm for QuestionsFile {}
