use runique::prelude::*;

model! {
    CustomFormSubmission,
    table: "custom_form_submissions",
    columns: camelCase,
    pk: id => Pk,
    {
        form_id: Pk [required],
        guild_id: text [required],
        // Guild of the network where the row was created.
        origin_guild_id: text [nullable],
        // Discord user ID (si soumis via bouton Discord)
        user_id: text [nullable],
        username: text [nullable],
        user_tag: text [nullable],
        // Réponses au formulaire
        data: json_binary [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: CustomForm via form_id [cascade, cascade] as "custom_form_submissions_formId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "custom_form_submissions_guildId_fkey",
    },
    meta: {
        indexes: [
            (form_id) as "custom_form_submissions_formId_idx",
            (form_id, created_at) as "custom_form_submissions_formId_createdAt_idx",
            (guild_id, user_id) as "custom_form_submissions_guildId_userId_idx",
        ],
    },
}
