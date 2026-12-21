use runique::prelude::*;

model! {
    StaffCallInvitee,
    table: "staff_call_invitees",
    columns: camelCase,
    pk: id => Pk,
    {
        call_id: Pk [required],
        // ID cuid du StaffMember
        staff_user_id: Pk [required],

        // Si et quand le membre a rejoint le call
        joined_at: timestamp [nullable],
    },
    relations: {
        belongs_to: StaffCall via call_id [cascade, cascade] as "staff_call_invitees_callId_fkey",
        belongs_to: StaffMember via staff_user_id [cascade, cascade] as "staff_call_invitees_staffUserId_fkey",
    },
    meta: {
        unique_together: [
            (call_id, staff_user_id) as "staff_call_invitees_callId_staffUserId_key",
        ],
    },
}
