//! What the planning writes the same way whatever it is: added, or changed in part.
use runique::prelude::{serde_json::Value, *};

use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{staff::answers::answer_of_write, visit::member_visit::Visit};
use guild_core::access::Own;
use guild_staff::agenda::{planned_calls, planned_meetings, tasks};
use tools::answers::route_answers::path_with;

#[derive(Clone, Copy)]
pub enum Planned {
    Meeting,
    Call,
    Absence,
    Task,
}

impl Planned {
    pub async fn add(self, visit: &Visit, body: Value) -> Result<Value, Failure> {
        let (engine, body) = (visit.engine(), JsonBody(body));
        let member = Own(visit.member.clone());
        match self {
            Self::Meeting => answer_of_write(planned_meetings::add(engine, member, body)).await,
            Self::Call => answer_of_write(planned_calls::add(engine, member, body)).await,
            Self::Absence => answer_of_write(guild_absences::add(engine, member, body)).await,
            Self::Task => answer_of_write(tasks::add(engine, visit.member.clone(), body)).await,
        }
    }

    pub async fn change(self, visit: &Visit, id: &str, body: Value) -> Result<Value, Failure> {
        let (engine, body) = (visit.engine(), JsonBody(body));
        let member = Own(visit.member.clone());
        match self {
            Self::Meeting => {
                answer_of_write(async {
                    let meeting = path_with("meeting_id", id)?;
                    planned_meetings::changes::change(engine, member, meeting, body).await
                })
                .await
            }
            Self::Call => {
                answer_of_write(async {
                    let call = path_with("call_id", id)?;
                    planned_calls::changes::change(engine, member, call, body).await
                })
                .await
            }
            Self::Absence => {
                answer_of_write(async {
                    let absence = path_with("absence_id", id)?;
                    guild_absences::decide(engine, member, absence, body).await
                })
                .await
            }
            Self::Task => {
                answer_of_write(async {
                    let task = path_with("task_id", id)?;
                    tasks::change(engine, visit.member.clone(), task, body).await
                })
                .await
            }
        }
    }
}
