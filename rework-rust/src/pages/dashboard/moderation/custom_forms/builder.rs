//! `/dashboard/{guild_id}/forms/builder/{form}`: the questions of a form, its
//! sections and its look, under edit.
use runique::prelude::serde_json::{Map, Value};
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use super::{MODULE, PATH, builder_of, is_form_id, texts};
use base_settings::SETTINGS;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    moderation::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use guild_custom_forms::{self as custom_forms, formulaires::FormContent};
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::htmx_forms::{is_from_htmx, refused, why_refused},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/form_builder.html";

const USUAL_COLOR: &str = "#6366f1";
const COLORS: [&str; 11] = [
    USUAL_COLOR,
    "#8b5cf6",
    "#ec4899",
    "#f43f5e",
    "#f97316",
    "#eab308",
    "#22c55e",
    "#14b8a6",
    "#0ea5e9",
    "#1d4ed8",
    "#374151",
];

/// Those the dashboard holds: nothing is asked of another site.
const FONTS: [&str; 3] = ["Inter", "Outfit", "JetBrains Mono"];

/// A kind of question, its text and its icon.
const KINDS: [(&str, &str, &str); 13] = [
    ("short_text", "fb_field_short_text", "type"),
    ("paragraph", "fb_field_paragraph", "align-left"),
    ("multiple_choice", "fb_field_multiple_choice", "circle-dot"),
    ("checkboxes", "fb_field_checkboxes", "check-square"),
    ("dropdown", "fb_field_dropdown", "arrow-down-circle"),
    (
        "linear_scale",
        "fb_field_linear_scale",
        "sliders-horizontal",
    ),
    (
        "multiple_choice_grid",
        "fb_field_multiple_choice_grid",
        "grid",
    ),
    ("checkbox_grid", "fb_field_checkbox_grid", "layout-grid"),
    ("date", "fb_field_date", "calendar"),
    ("time", "fb_field_time", "clock"),
    ("number", "fb_field_number", "hash"),
    ("email", "fb_field_email", "mail"),
    ("section_header", "fb_field_section_header", "heading"),
];

/// The texts the scripts fill or give to what is added.
const WORDS: &[&str] = &[
    "fb_border_radius",
    "fb_col_default",
    "fb_grid_cell",
    "fb_option_default",
    "fb_question_copy_suffix",
    "fb_question_default_title",
    "fb_row_default",
    "fb_save",
    "fb_saved_toast",
    "fb_saving",
    "fb_section_default_title",
];

#[derive(Deserialize)]
pub struct InPath {
    form: String,
}

/// `/custom-forms/{id}`.
#[derive(Deserialize)]
struct Answer {
    form: Form,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    name: String,
    description: Option<String>,
    structure: Option<Value>,
    theme: Option<Value>,
    custom_css: Option<String>,
}

/// What `pages/dashboard/moderation/form_builder.html` shows.
#[derive(Serialize)]
struct BuilderPage {
    is_off: bool,
    module: PageModule,
    forms: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    /// Where it is saved.
    sends: String,
    name: String,
    /// Who may not write it only sees it as it is answered.
    may_manage: bool,
    /// The form, in JSON.
    saved: String,
    /// `WORDS`, in JSON.
    words: String,
    address: String,
    colors: Vec<Color>,
    kinds: Vec<Kind>,
    fonts: Vec<String>,
}

/// The form, as the scripts read it back.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Edited<'a> {
    custom_css: &'a str,
    description: &'a str,
    name: &'a str,
    structure: Value,
    theme: Value,
}

#[derive(Serialize)]
struct Color {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Kind {
    id: &'static str,
    label: String,
    icon: &'static str,
}

pub async fn builder(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let id = in_path.ok().map(|Path(InPath { form })| form);
    let Some(id) = id.filter(|id| is_form_id(id)) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_off = state.is_off(MODULE);
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let answer = if is_off {
        None
    } else {
        read_answer::<Answer>(async {
            custom_forms::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("form_id", &id)?,
            )
            .await
        })
        .await
    };
    let page = BuilderPage {
        is_off,
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        forms: link_to(visit.guild_id(), PATH),
        content: answer.map(|Answer { form }| Content::of(visit.guild_id(), &id, form, may_manage)),
        text: kept_texts(texts::BUILDER),
    };
    Ok(visit.show(TEMPLATE, &shell, "builder", &page).await)
}

/// `POST /forms/builder/{form}`: the form as it is under edit. The page keeps what
/// it holds: it is only told that it is saved.
pub async fn save_content(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let id = request.get_path("form").unwrap_or_default().to_string();
    if id.is_empty() || !is_form_id(&id) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let back = builder_of(visit.guild_id(), &id);
    let form = request.form::<FormContent>(FormContent::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let path = format!("/custom-forms/{id}");
    match visit.send_to_bot(Method::PATCH, &path, &form.body()).await {
        Err(refusal) => Ok(refused(&request, from_bot(refusal), &back).await),
        Ok(_) if is_from_htmx(&request.headers) => Ok(StatusCode::NO_CONTENT.into_response()),
        Ok(_) => Ok(Redirect::to(&back).into_response()),
    }
}

impl Content {
    fn of(guild_id: &str, id: &str, form: Form, may_manage: bool) -> Self {
        let shaped = |saved: Option<Value>| {
            let saved = saved.filter(Value::is_object);
            saved.unwrap_or_else(|| Value::Object(Map::new()))
        };
        let theme = shaped(form.theme);
        let mut fonts: Vec<String> = FONTS.map(str::to_string).into();
        // The bot takes others, that the dashboard doesn't hold.
        if let Some(font) = theme["fontFamily"].as_str()
            && !FONTS.contains(&font)
        {
            fonts.push(font.to_string());
        }
        Self {
            may_manage,
            saved: serde_json::to_string(&Edited {
                custom_css: form.custom_css.as_deref().unwrap_or_default(),
                description: form.description.as_deref().unwrap_or_default(),
                name: &form.name,
                structure: shaped(form.structure),
                theme,
            })
            .unwrap_or_default(),
            words: serde_json::to_string(kept_texts(WORDS)).unwrap_or_default(),
            address: format!("{}/form/{id}", SETTINGS.dashboard_url),
            colors: COLORS
                .map(|value| Color {
                    value,
                    label: text_with("a11y_color", &[("color", value)]),
                })
                .into(),
            kinds: KINDS
                .map(|(id, label, icon)| Kind {
                    id,
                    label: text(label),
                    icon,
                })
                .into(),
            fonts,
            name: form.name,
            sends: builder_of(guild_id, id),
        }
    }
}
