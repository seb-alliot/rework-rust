//! What the visitors of a server's public pages send. The bot's routes
//! (`publicForms.ts`) hold the limits.
use form_shared::page_form::{
    Sent::{Json, Number, Words},
    page_form,
};

page_form!(
    /// The answers to a form of a server, by question: `form_answers.js` writes them, for
    /// a text picked may hold anything.
    FormAnswers,
    "form_answers",
    &[("answers", Json)],
);

page_form!(
    /// What a member writes to have their sanctions looked at again.
    Appeal,
    "appeal",
    &[("answers", Json), ("statements", Json)],
);

page_form!(
    /// What they answer to the staff.
    AppealResponse,
    "appeal_response",
    &[("response", Words)],
);

page_form!(
    /// The option picked in a question of a quiz, by its place.
    QuizAnswer,
    "quiz_answer",
    &[("optionIndex", Number)],
);
