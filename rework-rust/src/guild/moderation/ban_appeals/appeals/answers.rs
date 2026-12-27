//! What this page answers, as sent in JSON.
use runique::prelude::{Serialize, serde_json::Value};

use base_writing::format::iso_date;
use entities_sanctions::{ban_appeal as appeal, ban_appeal_sanction as contested};

#[derive(Serialize)]
pub struct AppealsAnswer<'a> {
    pub appeals: Vec<Contesting<'a, ContestedLine>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppealAnswer<'a> {
    pub appeal: Contesting<'a, ShownContested<'a>>,
    pub sanctions: Vec<ListedPastSanction>,
    pub previous_appeals: Vec<ListedEarlierAppeal>,
}

/// An appeal with the sanctions it contests.
#[derive(Serialize)]
pub struct Contesting<'a, S> {
    #[serde(flatten)]
    pub appeal: ShownAppeal<'a>,
    pub sanctions: Vec<S>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAppeal<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub user_tag: Option<&'a str>,
    pub avatar: Option<&'a str>,
    pub data: &'a Value,
    pub form_id: Option<&'a str>,
    pub status: &'static str,
    pub ban_reason: Option<&'a str>,
    pub staff_channel_id: Option<&'a str>,
    pub staff_message_id: Option<&'a str>,
    pub info_request: Option<&'a str>,
    pub info_response: Option<&'a str>,
    pub info_requested_at: Option<String>,
    pub messages: &'a Value,
    pub decided_by_user_id: Option<&'a str>,
    pub decided_by_tag: Option<&'a str>,
    pub decision_reason: Option<&'a str>,
    pub decided_at: Option<String>,
    pub dm_delivered: bool,
    pub created_at: String,
    pub updated_at: String,
}

impl<'a> ShownAppeal<'a> {
    pub fn of(appeal: &'a appeal::Model) -> Self {
        Self {
            id: &appeal.id,
            guild_id: &appeal.guild_id,
            user_id: &appeal.user_id,
            user_tag: appeal.user_tag.as_deref(),
            avatar: appeal.avatar.as_deref(),
            data: &appeal.data,
            form_id: appeal.form_id.as_deref(),
            status: appeal.status.db_value(),
            ban_reason: appeal.ban_reason.as_deref(),
            staff_channel_id: appeal.staff_channel_id.as_deref(),
            staff_message_id: appeal.staff_message_id.as_deref(),
            info_request: appeal.info_request.as_deref(),
            info_response: appeal.info_response.as_deref(),
            info_requested_at: appeal.info_requested_at.as_ref().map(iso_date),
            messages: &appeal.messages,
            decided_by_user_id: appeal.decided_by_user_id.as_deref(),
            decided_by_tag: appeal.decided_by_tag.as_deref(),
            decision_reason: appeal.decision_reason.as_deref(),
            decided_at: appeal.decided_at.as_ref().map(iso_date),
            dm_delivered: appeal.dm_delivered,
            created_at: iso_date(&appeal.created_at),
            updated_at: iso_date(&appeal.updated_at),
        }
    }
}

/// A contested sanction in the list of the appeals.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContestedLine {
    pub id: String,
    pub sanction_type: &'static str,
    pub outcome: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownContested<'a> {
    pub id: &'a str,
    pub appeal_id: &'a str,
    pub guild_id: &'a str,
    pub sanction_id: Option<&'a str>,
    pub sanction_type: &'static str,
    pub sanction_reason: &'a str,
    pub sanction_created_at: String,
    pub moderator_user_id: Option<&'a str>,
    pub moderator_tag: Option<&'a str>,
    pub member_statement: Option<&'a str>,
    pub outcome: &'static str,
    pub outcome_note: Option<&'a str>,
    pub decided_at: Option<String>,
    pub decided_by_user_id: Option<&'a str>,
    pub decided_by_tag: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
}

impl<'a> ShownContested<'a> {
    pub fn of(sanction: &'a contested::Model) -> Self {
        Self {
            id: &sanction.id,
            appeal_id: &sanction.appeal_id,
            guild_id: &sanction.guild_id,
            sanction_id: sanction.sanction_id.as_deref(),
            sanction_type: sanction.sanction_type.db_value(),
            sanction_reason: &sanction.sanction_reason,
            sanction_created_at: iso_date(&sanction.sanction_created_at),
            moderator_user_id: sanction.moderator_user_id.as_deref(),
            moderator_tag: sanction.moderator_tag.as_deref(),
            member_statement: sanction.member_statement.as_deref(),
            outcome: sanction.outcome.db_value(),
            outcome_note: sanction.outcome_note.as_deref(),
            decided_at: sanction.decided_at.as_ref().map(iso_date),
            decided_by_user_id: sanction.decided_by_user_id.as_deref(),
            decided_by_tag: sanction.decided_by_tag.as_deref(),
            created_at: iso_date(&sanction.created_at),
            updated_at: iso_date(&sanction.updated_at),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPastSanction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub status: &'static str,
    pub reason: String,
    pub created_at: String,
    pub moderator_tag: Option<String>,
    pub archived_at: Option<String>,
    pub appealable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedEarlierAppeal {
    pub id: String,
    pub status: &'static str,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub decision_reason: Option<String>,
}
