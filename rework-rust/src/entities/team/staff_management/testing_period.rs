use runique::prelude::*;

model! {
    TestingPeriod,
    table: "testing_periods",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        TestingPeriodStatus as "TestingPeriodStatus": [
            Ongoing = "ONGOING",
            Passed = "PASSED",
            Failed = "FAILED",
        ],
    },
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        mentor_id: Pk [nullable],

        start_date: timestamp [auto_now],
        end_date: timestamp [nullable],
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
        unlock_feature_keys: array(text) [nullable, default: []],

        notes: text [nullable],

        last_report_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "testing_periods_staffUserId_fkey",
        belongs_to: StaffMember via mentor_id [set_null, cascade] as "testing_periods_mentorId_fkey",
        belongs_to: StaffHierarchy via hierarchy_id [set_null, cascade] as "testing_periods_hierarchyId_fkey",
        belongs_to: DoingList via doing_list_id [set_null, cascade] as "testing_periods_doingListId_fkey",
        has_many: MentorReport via period_id as reports,
        has_many: TutoringChecklistProgress via period_id as checklist_progress,
        has_many: TutoringLog via period_id as logs,
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id, status) as "testing_periods_guildId_staffUserId_status_idx",
            (mentor_id, status) as "testing_periods_mentorId_status_idx",
            (guild_id, hierarchy_id) as "testing_periods_guildId_hierarchyId_idx",
        ],
    },
}
