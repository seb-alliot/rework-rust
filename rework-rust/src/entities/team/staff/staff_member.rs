use runique::prelude::*;

model! {
    StaffMember,
    table: "staff_members",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        grade: text [default: "Staff"],
        joined_staff_at: timestamp [auto_now],
        current_role_started_at: timestamp [auto_now],

        user_tag: text [nullable],
        username: text [nullable],
        display_name: text [nullable],
        avatar_url: text [nullable],

        is_tutor: bool [default: false],

        // Habilitations, purement informatives : un niveau général et un par pôle,
        // pris dans le catalogue du serveur. `poleClearances` : { hierarchyId: levelId }.
        general_clearance_id: Pk [nullable],
        pole_clearances: json_binary [default: "{}"],

        // Version du lien d'abonnement iCal : l'incrémenter révoque les liens déjà distribués.
        ical_token_version: int [default: 0],

        // Suspension : le membre reste dans l'annuaire avec son grade et son historique,
        // mais perd ses rôles Discord staff jusqu'à sa réintégration.
        suspended_at: timestamp [nullable],
        suspended_reason: text [nullable],
        suspended_by_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_members_guildId_fkey",
        belongs_to: StaffClearanceLevel via general_clearance_id [set_null, cascade] as "staff_members_generalClearanceId_fkey",
        has_many: StaffTask via assignee_id as assigned_tasks,
        has_many: StaffTask via creator_id as created_tasks,
        has_many: StaffCall via creator_id as created_calls,
        has_many: StaffCallInvitee via staff_user_id as call_participations,
        has_many: StaffWarning via staff_user_id as warnings,
        has_many: StaffBlacklist via staff_user_id as blacklist_entries,
        has_many: TestingPeriod via staff_user_id as testing_periods,
        has_many: TestingPeriod via mentor_id as mentored_members,
        has_many: MentorReport via author_id as mentor_reports,
        has_many: StaffResignation via staff_user_id as resignations,
        has_many: StaffAbsence via staff_user_id as absences,
        has_many: StaffMeetingPresence via staff_user_id as meeting_presences,
        has_many: StaffManagerNote via staff_user_id as manager_notes_about,
        has_many: StaffManagerNote via author_user_id as manager_notes_written,
        has_many: StaffPoll via author_user_id as polls_created,
        has_many: StaffPollVote via staff_user_id as poll_votes,
        has_many: StaffProcedureRead via staff_user_id as procedure_reads,
        has_many: StaffMemberHierarchyGrade via staff_member_id as hierarchy_grades,
        has_many: api_key via created_by_user_id as api_keys,
        has_many: StaffActivity via staff_user_id as activities,
        has_many: StaffVoiceSession via staff_user_id as voice_sessions,
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "staff_members_guildId_userId_key",
        ],
        indexes: [
            (guild_id, grade) as "staff_members_guildId_grade_idx",
            (guild_id, joined_staff_at) as "staff_members_guildId_joinedStaffAt_idx",
        ],
    },
}
