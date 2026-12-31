//! `/form/{form_id}`: a recruitment form or a custom one, filled in by anyone
//! who has its link. All its sections are in the page, whose script shows one at a time.
mod submit;
mod texts;

use runique::{
    axum::extract::Request,
    prelude::{serde_json::Value, *},
};

use super::{
    Visitor, is_plain,
    questions::{Question, Section, look_of, questions_of, sections_of},
    rendered,
};
use base_auth::signed_in::SignedIn;
use frontend::link_preview;
use guild_custom_forms::public_form::read_any;
use tools::{
    answers::route_answers::{path_with, read_answer},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

pub use submit::submit;

const TEMPLATE: &str = "pages/public_form.html";

/// What the script says.
const SAID: &[&str] = &[
    "pfm_invalid_email",
    "pfm_max",
    "pfm_min",
    "pfm_network",
    "pfm_next",
    "pfm_required",
    "pfm_send_failed",
    "pfm_sending",
    "pfm_submit",
];

#[derive(Deserialize)]
pub struct InPath {
    form_id: String,
}

/// `GET /api/public/forms/{form_id}`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    name: Option<String>,
    description: Option<String>,
    structure: Value,
    #[serde(default)]
    requires_discord_auth: bool,
    #[serde(default)]
    theme: Value,
    custom_css: Option<String>,
    form_type: Option<String>,
}

/// What `pages/public_form.html` shows.
#[derive(Serialize)]
struct FormPage {
    form_id: String,
    title: String,
    visitor: Option<Visitor>,
    sign_in: String,
    /// `None` for a form that doesn't exist, or is closed.
    form: Option<ShownForm>,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownForm {
    name: String,
    description: Option<String>,
    welcome: Option<String>,
    banner: Option<String>,
    logo: Option<String>,
    /// Of its theme, for the script.
    look: String,
    must_sign_in: bool,
    /// Its questions wait for the visitor to sign in.
    is_locked: bool,
    sections: Vec<ShownSection>,
}

#[derive(Serialize)]
struct ShownSection {
    about: Section,
    questions: Vec<Question>,
    /// The mark of a required answer is then explained above them.
    has_required: bool,
}

pub async fn public_form(
    Extension(engine): Extension<AEngine>,
    Path(InPath { form_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    if !is_plain(&form_id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let visitor = member.ok().map(|SignedIn(session)| Visitor::of(&session));
    let saved = read(engine, &form_id).await;
    let name = saved.as_ref().and_then(|form| form.name.clone());
    let shown = FormPage {
        title: name.unwrap_or_else(|| text("pfm_form")),
        sign_in: format!("/api/auth/discord/login?returnTo=/form/{form_id}"),
        form: saved.map(|form| ShownForm::of(form, visitor.as_ref())),
        form_id,
        visitor,
        said: kept_texts(SAID),
        text: kept_texts(texts::TEXTS),
    };
    rendered(request, TEMPLATE, "form", &shown).await
}

/// The form as its route gives it; `None` when it doesn't.
async fn read(engine: AEngine, form_id: &str) -> Option<Saved> {
    let form_id = path_with("form_id", form_id).ok()?;
    let form = read_answer::<Saved>(read_any(Extension(engine), form_id)).await?;
    form.structure.is_object().then_some(form)
}

fn of_theme(theme: &Value, name: &str) -> Option<String> {
    let written = theme[name].as_str().filter(|words| !words.is_empty());
    written.map(str::to_string)
}

impl ShownForm {
    fn of(form: Saved, visitor: Option<&Visitor>) -> Self {
        let is_locked = form.requires_discord_auth && visitor.is_none();
        let mut questions = if is_locked {
            Vec::new()
        } else {
            questions_of(&form.structure)
        };
        if let Some(visitor) = visitor {
            fill_who_asks(&mut questions, visitor);
        }
        let sections = sections_of(&form.structure).into_iter().enumerate();
        let sections = sections.map(|(at, about)| {
            let asked = questions.extract_if(.., |question| question.is_in(at));
            let asked: Vec<Question> = asked.collect();
            ShownSection {
                about,
                has_required: asked.iter().any(|question| question.is_required),
                questions: asked,
            }
        });
        Self {
            sections: sections.collect(),
            name: form.name.unwrap_or_default(),
            description: form.description.filter(|words| !words.is_empty()),
            welcome: of_theme(&form.theme, "welcomeText"),
            banner: of_theme(&form.theme, "bannerUrl"),
            logo: of_theme(&form.theme, "logoUrl"),
            look: look_of(&form.theme, &form.structure, form.custom_css.as_deref()),
            must_sign_in: form.requires_discord_auth,
            is_locked,
        }
    }
}

/// The id and the name of who is signed in, in the questions that ask for them.
fn fill_who_asks(questions: &mut [Question], visitor: &Visitor) {
    let known: [(&str, &[&str], &str); 2] = [
        ("discord_id", &["discord id"], &visitor.id),
        (
            "discord_username",
            &["pseudo discord", "discord username", "nom discord"],
            &visitor.username,
        ),
    ];
    for (id, labels, value) in known {
        let asking = questions.iter_mut().find(|one| one.asks_for(id, labels));
        if let Some(question) = asking {
            question.answered(value);
        }
    }
}
