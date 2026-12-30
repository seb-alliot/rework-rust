//! The end of an application: the candidate enters the staff.
// Bot: recruitmentService.ts, `hireCandidate`.
use runique::{prelude::*, translation::t};

use super::{Decision, steps::Steps, wrong};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_web::response::Failure;
use entities_questionnaires::recruitment_candidature::{
    self as candidature, CandidatureStatus, OralResult,
};
use entities_team::{
    staff_hierarchy as pole, staff_member, staff_member_hierarchy_grade as pole_grade,
    staff_role as grade,
};
use guild_recruitment_forms::open_positions::count_accepted;
use guild_staff_file::{NewTrial, Recruit, Team, recruit};
use member_notifications::kinds::{RECRUIT_PROMOTED, Severity};

/// The grade of a server that has none.
const FIRST_GRADE: &str = "Helper Test";

#[derive(DerivePartialModel)]
#[sea_orm(entity = "grade::Entity")]
struct Grade {
    name: String,
    hierarchy_id: Option<String>,
    enabled: bool,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "pole::Entity")]
struct Pole {
    id: String,
    name: String,
    is_staff: bool,
}

/// What a server has to place a newcomer.
struct Places {
    /// The lowest first.
    grades: Vec<Grade>,
    poles: Vec<Pole>,
}

impl Places {
    fn pole(&self, id: Option<&str>) -> Option<&Pole> {
        self.poles.iter().find(|pole| Some(pole.id.as_str()) == id)
    }

    fn is_outside(&self, grade: &Grade) -> bool {
        let pole = self.pole(grade.hierarchy_id.as_deref());
        pole.is_some_and(|pole| !pole.is_staff)
    }

    /// The first of the `wanted` grades there is in the pole, else the one of the
    /// beginners, else the lowest. Without a pole, never one outside the staff.
    fn grade(&self, pole_id: Option<&str>, wanted: [Option<&str>; 2]) -> Option<&Grade> {
        let offered: Vec<&Grade> = self
            .grades
            .iter()
            .filter(|grade| grade.enabled)
            .filter(|grade| pole_id.is_none() || grade.hierarchy_id.as_deref() == pole_id)
            .collect();
        let named = |name: &str| offered.iter().copied().find(|grade| grade.name == name);
        if let Some(found) = wanted.into_iter().flatten().find_map(named) {
            return Some(found);
        }
        let mut usual = offered
            .iter()
            .filter(|grade| pole_id.is_some() || !self.is_outside(grade))
            .peekable();
        let lowest = usual.peek().copied();
        let is_first = |grade: &&&Grade| {
            let name = grade.name.to_lowercase();
            name.contains("helper") || name.contains("test")
        };
        usual.find(is_first).or(lowest).copied()
    }
}

impl Decision<'_> {
    async fn places(&self) -> Result<Places, DbErr> {
        let db = self.db();
        let grades = search!(grade::Entity => GuildId eq self.staff_data_id, asc Level)
            .into_select()
            .into_partial_model::<Grade>()
            .all(db);
        let poles = search!(pole::Entity => GuildId eq self.staff_data_id)
            .into_select()
            .into_partial_model::<Pole>()
            .all(db);
        let (grades, poles) = tokio::try_join!(grades, poles)?;
        Ok(Places { grades, poles })
    }

    /// The main grade of who is already in the staff proper: a pole outside it doesn't
    /// take its place.
    async fn grade_kept(&self, account: &str, places: &Places) -> Result<Option<String>, DbErr> {
        let db = self.db();
        let line =
            search!(staff_member::Entity => GuildId eq self.staff_data_id, UserId eq account)
                .into_select()
                .select_only()
                .columns([staff_member::Column::Id, staff_member::Column::Grade])
                .into_tuple::<(String, String)>()
                .one(db)
                .await?;
        let Some((line, main_grade)) = line else {
            return Ok(None);
        };
        let mut grades = places.grades.iter();
        if !grades.any(|grade| grade.name == main_grade && places.is_outside(grade)) {
            return Ok(Some(main_grade));
        }
        let of_staff = places.poles.iter().filter(|pole| pole.is_staff);
        let of_staff: Vec<&str> = of_staff.map(|pole| pole.id.as_str()).collect();
        let held = search!(pole_grade::Entity => StaffMemberId eq line, HierarchyId in (of_staff))
            .count(db)
            .await?;
        Ok((held > 0).then_some(main_grade))
    }

    /// Takes the candidate in the staff, at the pole and the grade asked for, else at
    /// those the form sets.
    pub(super) async fn hire(
        &self,
        reason: Option<&str>,
        (pole_id, wanted): (Option<&str>, Option<&str>),
    ) -> Result<(), Failure> {
        let account = self.candidature.discord_id.as_deref();
        let account = account.ok_or_else(|| wrong("api.candidature_no_account"))?;
        let (form, places) = tokio::try_join!(self.form(), self.places())?;
        let form = form.as_ref();
        let steps = Steps::read(form.and_then(|form| form.recruitment_flow.as_ref()));
        let pole_id = pole_id.or_else(|| form?.hierarchy_id.as_deref());

        let target = places.grade(pole_id, [wanted, steps.grade.as_deref()]);
        let of_target = target.and_then(|grade| grade.hierarchy_id.as_deref());
        let pole = places.pole(pole_id.or(of_target));
        let outside = pole.filter(|pole| !pole.is_staff);
        if let (Some(pole), None) = (outside, target) {
            // Their line would pass for one of the staff.
            let why = t("api.candidature_pole_without_grade").replace("{}", &pole.name);
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
        }
        let grade = target.map_or(FIRST_GRADE, |grade| grade.name.as_str());
        let kept = match outside {
            Some(_) => self.grade_kept(account, &places).await?,
            None => None,
        };
        let usual_days = if outside.is_some() {
            0
        } else {
            NewTrial::USUAL_DAYS
        };

        let team = Team::of(self.engine, self.guild_id).await;
        let new = Recruit {
            user_id: account,
            grade,
            main_grade: kept.as_deref().unwrap_or(grade),
            pole_id: pole.map(|pole| pole.id.as_str()),
            trial_days: steps.trial_days.unwrap_or(usual_days),
            is_outside: outside.is_some(),
        };
        let line = recruit(&team, new).await?;
        self.write(candidature::ActiveModel {
            oral_result: Set(Some(OralResult::Passed)),
            oral_notes: Set(reason.map(str::to_string)),
            status: Set(CandidatureStatus::Approved),
            staff_member_id: Set(Some(line.id)),
            ..Default::default()
        })
        .await?;
        let was_accepted = self.candidature.status == CandidatureStatus::Approved;
        match self.candidature.custom_form_id.as_deref() {
            Some(form_id) if !was_accepted => count_accepted(self.db(), form_id).await,
            _ => self.follow_position().await,
        }
        let hired = BusinessEvent::RecruitmentHired {
            candidature_id: self.candidature.id.clone(),
            user_id: account.to_string(),
            staff_id: Some(self.actor_id.to_string()),
            grade: grade.to_string(),
        };
        announce(self.guild_id, &hired);

        let (title, message) = match outside {
            Some(pole) => {
                let message = self.said("joined_pole").replace("{pole}", &pole.name);
                (self.said("accepted_title"), message)
            }
            None => (self.said("promoted_title"), self.said("joined_team")),
        };
        let message = message.replace("{grade}", grade);
        let shown = (Severity::Success, "/");
        self.tell(account, &RECRUIT_PROMOTED, (&title, &message), shown)
            .await;
        Ok(())
    }
}
