use runique::prelude::*;

model! {
    StaffMeetingPresence,
    table: "staff_meeting_presences",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        PresenceStatus as "PresenceStatus": [
            Present = "PRESENT",
            Excused = "EXCUSED",
            Absent = "ABSENT",
        ],
    },
    {
        meeting_id: Pk [required],
        staff_user_id: Pk [required],
        status: choice [enum(PresenceStatus), default: "ABSENT"],
        check_in_at: timestamp [nullable],
        note: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: StaffMeeting via meeting_id [cascade, cascade] as "staff_meeting_presences_meetingId_fkey",
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_meeting_presences_staffUserId_fkey",
    },
    meta: {
        unique_together: [
            (meeting_id, staff_user_id) as "staff_meeting_presences_meetingId_staffUserId_key",
        ],
    },
}
