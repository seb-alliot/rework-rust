use runique::prelude::*;

model! {
    StaffCallInvitee,
    table: "staff_call_invitees",
    pk: id => Pk,
    {
        call_id: Pk [required],
        // ID cuid du StaffMember
        staff_user_id: Pk [required],

        // Si et quand le membre a rejoint le call
        joined_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: StaffCall via call_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
    },
    meta: {
        unique_together: [(call_id, staff_user_id)],
    },
}
