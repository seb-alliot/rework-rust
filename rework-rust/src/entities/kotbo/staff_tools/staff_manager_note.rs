use runique::prelude::*;

model! {
    StaffManagerNote,
    table: "staff_manager_notes",
    pk: id => Pk,
    {
        guild_id: text [required],
        staff_user_id: Pk [required],
        // StaffMember author
        author_user_id: Pk [required],
        content: text [required],

        // Rapport interne : titre + catégorie (NOTE, PRAISE, WARNING, FOLLOWUP), lien facultatif vers un avertissement staff
        title: text [nullable],
        category: text [default: "NOTE"],
        warning_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: StaffMember via staff_user_id [cascade],
        belongs_to: StaffMember via author_user_id [cascade],
    },
    meta: {
        indexes: [
            (staff_user_id),
            (guild_id),
        ],
    },
}
