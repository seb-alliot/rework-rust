//! Changing a card and giving it to members.
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{CardInPath, place_card, sent_fields::changes_in};
use crate::{
    Board, Doing, answer_of,
    finished_tasks::{is_finished, tell_finished},
    note,
    planning_tasks::{GivenTask, give, priority_of, progress_in, steps_of, tell_assignee},
    refused,
    sent::{self, TASKS},
    shown::Around,
    steps::{check_room, hold_list, name_among},
    tell_thread,
};
use base_bot::told::live_updates;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{
    doing_list_column as step, doing_list_item as card, staff_member, staff_task as task,
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server_of,
};

/// Who a request gives a card to.
enum Given {
    Nobody,
    To(Box<staff_member::Model>),
}

/// `PATCH /doing-lists/{list_id}/items/{item_id}`: changes the fields sent,
/// moves the card (`columnId`, `index`), gives it to a member of the staff
/// (`assigneeId`) or takes it back (`null`).
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CardInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let list = &board.list;
    let (before, steps) = tokio::join!(board.card(db, &path.item_id), steps_of(db, &list.id));
    let (before, steps) = (before?, steps?);

    let (changes, fields) = changes_in(db, list, &before, &body).await?;
    let moved_to = match body.get("columnId") {
        Some(sent) => {
            let found = steps
                .iter()
                .find(|step| Some(step.id.as_str()) == sent.as_str());
            Some(found.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_step_not_found"))?)
        }
        None => None,
    };
    let changes_step = moved_to.filter(|step| step.id != before.column_id);
    if let Some(step) = changes_step {
        check_room(db, step, Some(&before.id)).await?;
    }
    let index = sent::whole_number(body.get("index"));
    let given = given_in(db, &member.guild_id, &before, &body).await?;

    let transaction = db.begin().await?;
    if !fields.is_empty() {
        changes.update(&transaction).await?;
    }
    if moved_to.is_some() || index.is_some() {
        if let Some(step) = changes_step {
            hold_list(&transaction, &list.id).await?;
            check_room(&transaction, step, Some(&before.id)).await?;
        }
        let step_id = moved_to.map_or(before.column_id.as_str(), |step| step.id.as_str());
        place_card(&transaction, &before.id, step_id, index).await?;
    }
    let changing = Changing {
        member: &member,
        board: &board,
        steps: &steps,
        before: &before,
        given,
    };
    let was_finished = match &before.staff_task_id {
        Some(task_id) => is_finished(&transaction, task_id).await?,
        None => false,
    };
    let card = board.card(&transaction, &before.id).await?;
    let (card, handed) = changing.give_out(&transaction, card).await?;
    // The task follows the card: its title, its details, how far it is.
    let follows = matches!(handed, Handed::Again);
    if let Some(task_id) = card.staff_task_id.clone().filter(|_| !follows) {
        following(task_id, &card, &steps)
            .update(&transaction)
            .await?;
    }
    transaction.commit().await?;

    if !was_finished {
        tell_finished(db, card.staff_task_id.as_slice()).await;
    }
    changing.tell_handed(db, &card, handed).await;
    changing.tell(db, &card, fields).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let around = Around::of(db, std::slice::from_ref(&card)).await?;
    Ok(answer_of("item", around.shown(&card)))
}

/// What became of who holds a card.
enum Handed {
    Unchanged,
    TakenBack,
    /// Its task goes to someone else, and already follows the card.
    Again,
    /// To someone, by a task just made.
    Out(GivenTask),
}

/// A card whose fields and place are written.
struct Changing<'a> {
    member: &'a InGuild,
    board: &'a Board,
    steps: &'a [step::Model],
    before: &'a card::Model,
    given: Option<Given>,
}

impl Changing<'_> {
    /// Gives the card, or takes it back. Who it is given to is held by a task of the
    /// planning: taking the card back removes the task, giving a card that has none
    /// makes one.
    async fn give_out<C: ConnectionTrait>(
        &self,
        db: &C,
        mut card: card::Model,
    ) -> Result<(card::Model, Handed), DbErr> {
        match (&self.given, card.staff_task_id.clone()) {
            (Some(Given::Nobody), Some(task_id)) => {
                task::Entity::delete_by_id(task_id).exec(db).await?;
                card.staff_task_id = None;
                Ok((card, Handed::TakenBack))
            }
            (Some(Given::To(assignee)), Some(task_id)) => {
                task::ActiveModel {
                    assignee_id: Set(assignee.id.clone()),
                    ..following(task_id, &card, self.steps)
                }
                .update(db)
                .await?;
                Ok((card, Handed::Again))
            }
            (Some(Given::To(assignee)), None) => {
                let data_id = &self.board.data_id;
                let given = give(db, self.member, data_id, &card, assignee).await?;
                card = card::ActiveModel {
                    id: Unchanged(card.id),
                    staff_task_id: Set(Some(given.task_id.clone())),
                    ..Default::default()
                }
                .update(db)
                .await?;
                Ok((card, Handed::Out(given)))
            }
            (Some(Given::Nobody) | None, _) => Ok((card, Handed::Unchanged)),
        }
    }

    /// The journal, and who a card is newly given to.
    async fn tell_handed(&self, db: &ADb, card: &card::Model, handed: Handed) {
        let action = match &handed {
            Handed::Unchanged => return,
            Handed::TakenBack => "Attribution retirée",
            Handed::Again => "Carte réattribuée",
            Handed::Out(_) => "Carte attribuée",
        };
        if let (Handed::Out(given), Some(Given::To(assignee))) = (&handed, &self.given) {
            tell_assignee(db, self.member, card, assignee, given).await;
        }
        let details = format!("« {} » dans « {} ».", card.title, self.board.list.name);
        note(db, self.member, action, &details).await;
    }

    /// The thread of the card: what changed, a new place in its step aside.
    async fn tell(&self, db: &ADb, card: &card::Model, fields: Vec<&str>) {
        let tell = |kind, data| tell_thread(db, self.member, self.board, &card.id, kind, data);
        if card.column_id != self.before.column_id {
            let places = json!({
                "from": name_among(self.steps, &self.before.column_id),
                "to": name_among(self.steps, &card.column_id),
            });
            tell("moved", Some(places)).await;
        }
        match &self.given {
            Some(Given::To(assignee)) => {
                let name = [&assignee.display_name, &assignee.username]
                    .into_iter()
                    .flatten()
                    .find(|name| !name.is_empty());
                let name = json!({ "name": name.map_or("", String::as_str) });
                tell("assigned", Some(name)).await;
            }
            Some(Given::Nobody) if self.before.staff_task_id.is_some() => {
                tell("unassigned", None).await;
            }
            _ => {}
        }
        if !fields.is_empty() {
            tell("updated", Some(json!({ "fields": fields }))).await;
        }
    }
}

/// What the task `task_id` takes from its card.
fn following(task_id: String, card: &card::Model, steps: &[step::Model]) -> task::ActiveModel {
    task::ActiveModel {
        id: Unchanged(task_id),
        title: Set(card.title.clone()),
        description: Set(card.description.clone()),
        priority: Set(priority_of(card)),
        due_date: Set(card.due_date),
        status: Set(progress_in(steps, &card.column_id)),
        ..Default::default()
    }
}

/// Who the request gives the card to; `None` when it doesn't say.
async fn given_in(
    db: &ADb,
    guild_id: &str,
    card: &card::Model,
    body: &Value,
) -> Result<Option<Given>, Failure> {
    let Some(sent) = body.get("assigneeId") else {
        return Ok(None);
    };
    if sent.is_null() {
        if card.source_module.as_deref() == Some(TASKS) {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.list_task_keeps_assignee",
            ));
        }
        return Ok(Some(Given::Nobody));
    }
    let Some(id) = sent.as_str() else {
        return Ok(None);
    };
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let assignee = search!(staff_member::Entity => Id eq id, GuildId eq staff_data_id)
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_assignee_not_staff"))?;
    Ok(Some(Given::To(Box::new(assignee))))
}
