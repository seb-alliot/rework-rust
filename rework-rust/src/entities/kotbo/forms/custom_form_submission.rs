use runique::prelude::*;

model! {
    CustomFormSubmission,
    table: "custom_form_submissions",
    pk: id => Pk,
    {
        form_id: Pk [required],
        guild_id: text [required],
        // Discord user ID (si soumis via bouton Discord)
        user_id: text [nullable],
        username: text [nullable],
        user_tag: text [nullable],
        // Réponses au formulaire
        data: json [required],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: CustomForm via form_id [cascade],
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (form_id),
            (form_id, created_at),
            (guild_id, user_id),
        ],
    },
}
