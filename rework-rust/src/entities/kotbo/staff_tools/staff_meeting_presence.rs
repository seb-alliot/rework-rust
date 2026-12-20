use runique::prelude::*;

model! {
    StaffMeetingPresence,
    table: "staff_meeting_presences",
    pk: id => Pk,
    enums: {
        PresenceStatus: [
            Present = "PRESENT",
            Excused = "EXCUSED",
            Absent = "ABSENT",
        ],
    },
    {
        meeting_id: Pk [required],
        staff_user_id: Pk [required],
        status: choice [enum(PresenceStatus), default: "ABSENT"],
        check_in_at: timestamp_tz [nullable],
        note: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: StaffMeeting via meeting_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        unique_together: [(meeting_id, staff_user_id)],
    },
}
