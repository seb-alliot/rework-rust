//! The challenges of a CTF.
use runique::{http::request::Request as Page, prelude::*};

use super::{Place, draw, taken_off};
use crate::{
    address_of,
    answer::{self, Event},
    event_in, named,
};
use base::common::web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use entities_community_life::event::EventType;
use guild_events::{
    contents::Contents,
    formulaires::{CtfChallenge, WrittenChallenge},
};
use tools::{
    forms::{
        form_choices::{Choice, with_missing_choices},
        htmx_forms::{check_token, is_from_htmx, refused, saved_form, why_refused},
    },
    writing::translated_texts::text,
};

const CHALLENGE: &str = "pages/dashboard/moderation/_event_challenge.html";

/// `components/events/ctf_challenges.html`.
#[derive(Serialize)]
pub struct ChallengeRow {
    pub(super) form: CtfChallenge,
    place: Place,
    title: String,
    description: String,
    flag: String,
    points: i32,
    xp_reward: i32,
    role: String,
    roles: Vec<Choice>,
    pub(super) image_url: String,
}

impl ChallengeRow {
    pub(super) fn of(form: CtfChallenge, roles: Vec<Choice>, place: Place) -> Self {
        let written = form.written();
        Self {
            form,
            place,
            title: written.title,
            description: written.description,
            flag: written.flag,
            points: written.points,
            xp_reward: written.xp_reward,
            role: written.role_id.unwrap_or_default(),
            roles,
            image_url: written.image_url.unwrap_or_default(),
        }
    }

    /// The challenges of `event`, as they are saved.
    pub async fn of_event(request: &Page, event: &Event, visit: &Visit) -> Vec<Self> {
        let editor = address_of(visit.guild_id(), &event.id);
        let roles = server_choices::roles(visit).await.unwrap_or_default();
        let rows = event.ctf_challenges.iter().map(|challenge| {
            let roles = with_missing_choices(roles.clone(), &[&challenge.role_id_reward], "@");
            let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
            form.offer(named(roles.clone()));
            form.show(&challenge.written());
            let id = Some(challenge.id.as_str());
            let place = Place::of(&editor, "challenges", id, event.is_live());
            Self::of(form, roles, place)
        });
        rows.collect()
    }
}

impl answer::Challenge {
    pub(super) fn written(&self) -> WrittenChallenge {
        WrittenChallenge {
            title: self.title.clone(),
            description: self.description.clone().unwrap_or_default(),
            flag: self.flag.clone(),
            points: self.points,
            xp_reward: self.xp_reward,
            role_id: self.role_id_reward.clone(),
            image_url: self.image_url.clone(),
        }
    }
}

/// `GET /events/edit/{event_id}/challenges/new`: one more challenge to fill in.
pub async fn new_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    ctf.check_not_live()?;
    let roles = server_choices::roles(&visit).await.unwrap_or_default();
    let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
    form.offer(named(roles.clone()));
    form.show(&WrittenChallenge {
        title: text("eve_new_challenge_default"),
        description: String::new(),
        flag: "FLAG{...}".to_string(),
        points: 100,
        xp_reward: 0,
        role_id: None,
        image_url: None,
    });
    let editor = address_of(visit.guild_id(), &event_id);
    let row = ChallengeRow::of(form, roles, Place::of(&editor, "challenges", None, false));
    Ok(draw(request, CHALLENGE, row))
}

/// `POST /events/edit/{event_id}/challenges`, for a new one, and
/// `…/challenges/{challenge_id}`.
pub async fn save_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let editor = address_of(visit.guild_id(), &event_id);
    let id = request.get_path("challenge_id").map(str::to_string);
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    let is_live = ctf.check_not_live().is_err();
    let place = |id: Option<&str>| Place::of(&editor, "challenges", id, is_live);
    let roles = server_choices::roles(&visit).await.unwrap_or_default();
    let mut form = request.form::<CtfChallenge>(CtfChallenge::NAME);
    // The one it has stays, gone from the server or not.
    let picked = form.written().role_id;
    let roles = with_missing_choices(roles, &[&picked], "@");
    form.offer(named(roles.clone()));
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) if is_from_htmx(&request.headers) => {
            let row = ChallengeRow::of(form, roles, place(id.as_deref()));
            return Ok(draw(request, CHALLENGE, row));
        }
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &editor).await),
    };
    let written = form.written();
    let id = match id {
        Some(id) => ctf.change_challenge(&id, written).await.map(|()| id),
        None => ctf.add_challenge(written).await,
    };
    match id {
        Err(why) => Ok(refused(&request, why, &editor).await),
        Ok(_) if !is_from_htmx(&request.headers) => Ok(Redirect::to(&editor).into_response()),
        Ok(id) => {
            let row = ChallengeRow::of(form, roles, place(Some(&id)));
            Ok(saved_form(draw(request, CHALLENGE, row)))
        }
    }
}

/// `POST /events/edit/{event_id}/challenges/{challenge_id}/delete`
pub async fn delete_challenge(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let id = request.get_path("challenge_id").unwrap_or_default();
    let event_id = event_in(&request).unwrap_or_default();
    let ctf = Contents::of(&engine, &visit.member, &event_id, EventType::Ctf).await?;
    let removed = ctf.remove_challenge(id).await;
    Ok(taken_off(&visit, &request, &event_id, removed).await)
}
