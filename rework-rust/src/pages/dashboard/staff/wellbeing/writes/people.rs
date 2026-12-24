//! The people the cell follows.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Told, told};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{NoteExtension, ProfileNote, ProfileTags},
};
use pages_core::dashboard::{
    shared::{
        answers::route_answers::path_of, forms::htmx_forms::check_action,
        page::member_visit::OwnVisit,
    },
    staff::answers::{answer_of_write, named},
};

/// `POST /wellbeing/profiles/{user_id}/tags`.
pub async fn tag_person(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let Extension(engine) = visit.engine();
        let form = request.form::<ProfileTags>(ProfileTags::NAME);
        let sent = wellbeing::people::profile_changes::write_tags_sent(
            &engine,
            &visit.member,
            &id,
            form,
            &request,
        );
        answer_of_write(sent).await?;
        Ok(Told::person_changed(&id, None))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/profiles/{user_id}/notes`. Who just wrote a sensitive note still
/// reads it: the script is told which one it is.
pub async fn add_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let Extension(engine) = visit.engine();
        let form = request.form::<ProfileNote>(ProfileNote::NAME);
        let sent = wellbeing::people::profile_changes::add_note_sent(
            &engine,
            &visit.member,
            &id,
            form,
            &request,
        );
        let answer = answer_of_write(sent).await?;
        let mut told = Told::person_changed(&id, Some("toast_wb_note_saved"));
        if answer["note"]["sensitive"] == true {
            told.detail["revealed"] = answer["note"]["id"].clone();
        }
        Ok(told)
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// The person and the note of the address.
fn note_in(request: &Page) -> Value {
    json!({
        "subject_user_id": named(request, "user_id"),
        "note_id": named(request, "note_id"),
    })
}

/// `POST /wellbeing/profiles/{user_id}/notes/{note_id}/extend`.
pub async fn extend_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        let Extension(engine) = visit.engine();
        let note_id = named(&request, "note_id");
        let form = request.form::<NoteExtension>(NoteExtension::NAME);
        let sent = wellbeing::people::profile_changes::extend_note_sent(
            &engine,
            &visit.member,
            (&id, &note_id),
            form,
            &request,
        );
        answer_of_write(sent).await?;
        let said = Some("toast_wb_profile_note_extended");
        Ok(Told::person_changed(&id, said))
    };
    let done = done.await;
    told(&visit, &request, done).await
}

/// `POST /wellbeing/profiles/{user_id}/notes/{note_id}/delete`.
pub async fn delete_person_note(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let id = named(&request, "user_id");
    let done = async {
        check_action(&request).await?;
        let sent = answer_of_write(async {
            let note = path_of(note_in(&request))?;
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::people::profile_changes::remove_note(engine, member, note).await
        });
        sent.await?;
        Ok(Told::person_changed(
            &id,
            Some("toast_wb_profile_note_deleted"),
        ))
    };
    let done = done.await;
    told(&visit, &request, done).await
}
