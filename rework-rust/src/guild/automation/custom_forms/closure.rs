//! When a form closes by itself: its date has passed, or it has all its answers.
// Bot: formClosure.ts; customFormService.ts, `syncFormClosure`.
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use entities_questionnaires::{custom_form as form, custom_form_submission as answer};
use guild_recruitment_forms::open_positions::{
    FULL, PAST_ITS_DATE, change_as_read, is_closed_by_its_limits, panels,
};

/// What a form is limited to.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub(super) closes_at: Option<NaiveDateTime>,
    pub(super) most: Option<i32>,
}

impl Limits {
    pub(super) fn of(form: &form::Model) -> Self {
        Self {
            closes_at: form.closes_at,
            most: form.max_submissions,
        }
    }

    /// What closes the form now, once it has `answers`; `None` while it takes another.
    pub(super) fn reached(&self, answers: u64) -> Option<&'static str> {
        if self.closes_at.is_some_and(|at| at <= now()) {
            return Some(PAST_ITS_DATE);
        }
        let most = self.most.map(|most| u64::try_from(most).unwrap_or(0));
        most.is_some_and(|most| answers >= most).then_some(FULL)
    }

    /// How many answers the form has, when their number matters.
    pub(super) async fn answers<C: ConnectionTrait>(
        &self,
        db: &C,
        form_id: &str,
    ) -> Result<u64, DbErr> {
        if self.most.is_none() {
            return Ok(0);
        }
        search!(answer::Entity => FormId eq form_id)
            .into_select()
            .count(db)
            .await
    }
}

/// Why the form takes no more answers, as its readers are told; `None` while it does.
pub async fn why_closed(
    db: &ADb,
    form: &form::Model,
    lang: &Lang,
) -> Result<Option<String>, DbErr> {
    let limits = Limits::of(form);
    let answers = limits.answers(db, &form.id).await?;
    Ok(limits.reached(answers).map(|reached| said(reached, lang)))
}

/// Closes the forms whose date has passed.
// Bot: customFormService.ts, `closeExpiredForms`.
pub async fn close_expired(db: &ADb) -> Result<(), DbErr> {
    let expired: Vec<String> = search!(form::Entity => IsActive eq true, ClosesAt lte now())
        .into_select()
        .select_only()
        .column(form::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    for form_id in &expired {
        follow(db, form_id).await;
    }
    Ok(())
}

/// What someone who comes too late is told.
pub(super) fn said(reached: &str, lang: &Lang) -> String {
    let key = if reached == PAST_ITS_DATE {
        "bot.y6_formclosure_date"
    } else {
        "bot.y6_formclosure_full"
    };
    lang.get(key).into_owned()
}

/// Closes the form or opens it again by its limits. The answers are checked against them
/// one by one: this state is only shown, and a failure is logged.
pub(super) async fn follow(db: &ADb, form_id: &str) {
    match opened_or_closed(db, form_id).await {
        Ok(true) => panels::refresh(db, form_id).await,
        Ok(false) => {}
        Err(error) => tracing::error!(%error, form_id, "fermeture du formulaire non appliquée"),
    }
}

/// Whether the panels of the recruitment have to say so.
async fn opened_or_closed(db: &ADb, form_id: &str) -> Result<bool, DbErr> {
    let Some(form) = search!(form::Entity => Id eq form_id).first(db).await? else {
        return Ok(false);
    };
    let limits = Limits::of(&form);
    let reason = form.auto_closed_reason.as_deref();
    let was_closed_here = is_closed_by_its_limits(reason);
    // What the staff or the limits of the recruitment closed stays closed.
    let has_none = limits.closes_at.is_none() && limits.most.is_none();
    if (has_none || !form.is_active) && !was_closed_here {
        return Ok(false);
    }
    let reached = limits.reached(limits.answers(db, form_id).await?);
    if form.is_active == reached.is_none() && reason == reached {
        return Ok(false);
    }
    let changes = form::ActiveModel {
        is_active: Set(reached.is_none()),
        auto_closed_reason: Set(reached.map(String::from)),
        ..Default::default()
    };
    let is_changed = change_as_read(db, &form, changes).await?;
    Ok(is_changed && form.is_recruitment)
}
