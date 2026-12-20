use runique::prelude::*;

model! {
    TestingPeriod,
    table: "testing_periods",
    pk: id => Pk,
    enums: {
        TestingPeriodStatus: [
            Ongoing = "ONGOING",
            Passed = "PASSED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        mentor_id: Pk [nullable],

        start_date: timestamp_tz [auto_now],
        end_date: timestamp_tz [nullable],
        // ONGOING, PASSED, FAILED
        status: choice [enum(TestingPeriodStatus), default: "ONGOING"],

        planned_duration_days: int [default: 14],
        target_grade: text [nullable],
        // Hiérarchie ciblée, détermine quelle checklist de tutorat s'applique
        hierarchy_id: Pk [nullable],
        // Liste de suivi des missions confiées pendant le tutorat : ses cartes sont
        // attribuées au tutoré et apparaissent dans son planning.
        doing_list_id: Pk [nullable],
        // Modules du dashboard débloqués pour le tutoré quand le tutorat est validé.
        unlock_feature_keys: json [default: "[]"],

        notes: text [nullable],

        last_report_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade],
        belongs_to: StaffMember via mentor_id [set_null],
        belongs_to: StaffHierarchy via hierarchy_id [set_null],
        belongs_to: DoingList via doing_list_id [set_null],
        has_many: MentorReport via period_id as reports,
        has_many: TutoringChecklistProgress via period_id as checklist_progress,
        has_many: TutoringLog via period_id as logs,
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id, status),
            (mentor_id, status),
            (guild_id, hierarchy_id),
        ],
    },
}
