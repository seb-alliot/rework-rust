use runique::prelude::*;

model! {
    StaffAbsence,
    table: "staff_absences",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        AbsenceStatus as "AbsenceStatus": [
            Pending = "PENDING",
            Acknowledged = "ACKNOWLEDGED",
            Approved = "APPROVED",
            Rejected = "REJECTED",
            Canceled = "CANCELED",
            Ended = "ENDED",
        ],
    },
    {
        guild_id: text [required],
        staff_user_id: Pk [required],

        start_date: timestamp [required],
        end_date: timestamp [nullable],
        reason: text [required],
        kind: text [default: "Autre", column: "type"],
        message: text [nullable],
        is_indefinite: bool [default: false],
        notify_on_mention: bool [default: false],
        status: choice [enum(AbsenceStatus), default: "PENDING"],
        is_void: bool [default: false],
        superior_user_id: text [nullable],
        superior_notified_at: timestamp [nullable],

        decision_by_user_id: text [nullable],
        decision_note: text [nullable],
        decided_at: timestamp [nullable],
        ended_by_user_id: text [nullable],
        ended_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_absences_staffUserId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_absences_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id) as "staff_absences_guildId_staffUserId_idx",
            (guild_id, status) as "staff_absences_guildId_status_idx",
        ],
    },
}
