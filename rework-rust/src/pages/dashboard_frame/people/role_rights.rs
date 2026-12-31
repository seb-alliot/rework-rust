//! What each role may do in a section, for the page of this section to change it.
//! The management centre shows them for all the sections.
use runique::{http::request::Request as Page, prelude::*};

use crate::{
    communication::answers::written_by,
    economy::page_writes::sent_form_values,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use form_shared::role_access::RoleAccess;
use guild_core::notifications::feature_settings;
use guild_settings::sections;
use tools::{
    answers::route_answers::{path_with, read_answer},
    forms::{
        form_choices::{Choice, with_missing_ids},
        htmx_forms::{is_from_htmx, refused, saved_form},
    },
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// Their name in a rule, and their label.
const RIGHTS: [(&str, &str); 4] = [
    ("canView", "rp_perm_view"),
    ("canModerate", "rp_perm_moderate"),
    ("canConfigure", "rp_perm_configure"),
    ("canDelete", "rp_perm_delete"),
];

/// The form alone, once it is saved.
const PART: &str = "pages/dashboard/_role_rights.html";

const TEXTS: &[&str] = &[
    "rp_add_role",
    "rp_delete_rule_title",
    "rp_desc",
    "rp_empty_state",
    "rp_save_permissions",
    "rp_select_role_placeholder",
    "rp_title",
    "sc_settings_saved",
];

/// What `feature_settings` answers.
#[derive(Deserialize)]
struct Answer {
    features: Vec<Feature>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feature {
    feature_key: String,
    #[serde(default)]
    role_access_by_role: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    role_id: String,
    #[serde(default)]
    can_view: bool,
    #[serde(default)]
    can_moderate: bool,
    #[serde(default)]
    can_configure: bool,
    #[serde(default)]
    can_delete: bool,
}

/// As `components/forms/role_rights.html` takes it.
#[derive(Serialize)]
pub struct RoleRights {
    section: String,
    /// Where the form is sent.
    address: String,
    count: Option<String>,
    roles: Vec<Choice>,
    rows: Vec<Row>,
    /// What a role just added may do.
    new: Vec<Right>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Row {
    role: String,
    rights: Vec<Right>,
}

#[derive(Serialize)]
struct Right {
    name: &'static str,
    label: String,
    is_on: bool,
}

impl RoleRights {
    /// Those of `section`; `None` when it isn't known, or can't be read.
    pub async fn ask(visit: &Visit, section: &str) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(feature_settings::read(visit.engine(), visit.member.clone())),
            server_choices::roles(visit),
        );
        let feature = answer?
            .features
            .into_iter()
            .find(|feature| feature.feature_key == section)?;
        let rules = feature.role_access_by_role;
        Some(Self {
            section: section.to_string(),
            address: format!("/dashboard/{}/role-rights/{section}/save", visit.guild_id()),
            count: (!rules.is_empty()).then(|| {
                text_with(
                    "rp_configured_count",
                    &[("count", &rules.len().to_string())],
                )
            }),
            roles: with_missing_ids(
                roles.unwrap_or_default(),
                rules.iter().map(|rule| rule.role_id.as_str()),
                "@",
            ),
            rows: rules
                .into_iter()
                .map(|rule| Row {
                    rights: rights([
                        rule.can_view,
                        rule.can_moderate,
                        rule.can_configure,
                        rule.can_delete,
                    ]),
                    role: rule.role_id,
                })
                .collect(),
            new: rights([true, false, false, false]),
            text: kept_texts(TEXTS),
        })
    }
}

fn rights(values: [bool; RIGHTS.len()]) -> Vec<Right> {
    RIGHTS
        .into_iter()
        .zip(values)
        .map(|((name, label), is_on)| Right {
            name,
            label: text(label),
            is_on,
        })
        .collect()
}

/// `POST /dashboard/{guild_id}/role-rights/{section}/save`. For
/// administrators, as `Visit` asks of a write.
pub async fn save(visit: Visit, request: Page) -> Response {
    let section = request.part("section");
    let written = async {
        let body = sent_form_values::<RoleAccess>(&request).await?;
        let section = path_with("key", section)?;
        let member = visit.member.clone();
        let saved = sections::replace_role_rules(visit.engine(), member, section, JsonBody(body));
        written_by(saved).await
    };
    let written: Result<_, Failure> = written.await;
    // Without htmx, the page it comes from is opened again.
    let back = visit.headers().get("referer");
    let back = back.and_then(|page| page.to_str().ok()).unwrap_or("/");
    if let Err(failure) = written {
        return refused(&request, failure, back).await;
    }
    if !is_from_htmx(&request.headers) {
        return Redirect::to(back).into_response();
    }
    match RoleRights::ask(&visit, section).await {
        Some(rights) => {
            let part = render_page(request, PART, None, "rights", &rights);
            saved_form(part)
        }
        None => StatusCode::BAD_GATEWAY.into_response(),
    }
}
