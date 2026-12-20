use runique::prelude::*;

model! {
    StaffAbsence,
    table: "staff_absences",
    pk: id => Pk,
    enums: {
        AbsenceStatus: [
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

        start_date: timestamp_tz [required],
        end_date: timestamp_tz [nullable],
        reason: text [required],
        kind: text [default: "Autre"],
        message: text [nullable],
        is_indefinite: bool [default: false],
        notify_on_mention: bool [default: false],
        status: choice [enum(AbsenceStatus), default: "PENDING"],
        is_void: bool [default: false],
        superior_user_id: text [nullable],
        superior_notified_at: timestamp_tz [nullable],

        decision_by_user_id: text [nullable],
        decision_note: text [nullable],
        decided_at: timestamp_tz [nullable],
        ended_by_user_id: text [nullable],
        ended_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMember via staff_user_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, staff_user_id),
            (guild_id, status),
        ],
    },
}
