//! What the others read of the member: their bio, and whether their page is shown.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    PATH,
    member::{Member, answer, failed},
    texts::TEXTS,
};
use dashboard_frame::{economy::page_writes::sent_form_values, visit::member_visit::render_page};
use forms_user::PublicProfile as SentProfile;
use guild_core::user::public_profile;
use tools::{
    answers::route_answers::{read_answer_or_why, read_long_answer_or_why},
    forms::htmx_forms::{refused, telling_failure_in_page},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/member_space/_public_profile.html";
const LONGEST_BIO: usize = 500;

/// `GET /api/public/profile/{user_id}`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    bio: Option<String>,
    is_private: Option<bool>,
}

#[derive(Default, Serialize)]
struct PublicProfile {
    bio: String,
    is_public: bool,
    /// Without a message ever written before the bot, there is no profile to write in.
    has_none: bool,
}

#[derive(Serialize)]
struct Shown {
    profile: PublicProfile,
    /// As the browser counts.
    length: usize,
    longest_bio: usize,
    text: &'static Texts,
}

/// `GET /me/profile`
pub async fn show(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let user_id = member.session.user_id.as_str();
    let own = public_profile::read_as(&engine, Some(user_id), user_id);
    let saved = read_answer_or_why::<Saved>(own).await;
    match saved {
        Ok(saved) => {
            let profile = PublicProfile {
                bio: saved.bio.unwrap_or_default(),
                is_public: saved.is_private == Some(false),
                has_none: false,
            };
            drawn(request, profile)
        }
        Err(_) => {
            let empty = drawn(request, PublicProfile::default());
            telling_failure_in_page(empty, &text("me_load_error"))
        }
    }
}

/// `POST /me/profile/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: Member,
    request: Page,
) -> Response {
    let sent = match sent_form_values::<SentProfile>(&request).await {
        Ok(sent) => sent,
        Err(failure) => return refused(&request, failure, PATH).await,
    };
    let is_public = sent["isPublic"] == true;
    let body = json!({ "bio": sent["bio"], "isProfilePrivate": !is_public });
    let saved = public_profile::save_own(&engine, &member.session, &body);
    let saved = read_long_answer_or_why::<Value>(saved).await;
    let saved = match saved {
        Err(refusal) if refusal.status == StatusCode::NOT_FOUND => {
            let kept = PublicProfile {
                bio: words(&sent["bio"]),
                is_public,
                has_none: true,
            };
            return drawn(request, kept);
        }
        Err(refusal) => Err(failed(refusal.status, "me_save_error")),
        Ok(saved) => {
            let profile = &saved["profile"];
            Ok(PublicProfile {
                bio: words(&profile["bio"]),
                is_public: profile["isProfilePrivate"] == false,
                has_none: false,
            })
        }
    };
    answer(request, saved, "me_saved", drawn).await
}

fn words(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn drawn(request: Page, profile: PublicProfile) -> Response {
    let shown = Shown {
        length: profile.bio.encode_utf16().count(),
        profile,
        longest_bio: LONGEST_BIO,
        text: kept_texts(TEXTS),
    };
    render_page(request, TEMPLATE, None, "shown", &shown)
}
