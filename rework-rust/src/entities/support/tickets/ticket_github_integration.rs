use runique::prelude::*;

// GitHub repository where the staff creates an issue from a ticket.
model! {
    TicketGithubIntegration,
    table: "ticket_github_integrations",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // "owner/repository"
        repo: text [required],
        // Encrypted, never sent back
        token_enc: text [required],
        // Labels set on each created issue
        labels: array(text) [default: []],

        issues_created: int [default: 0],
        last_ok_at: timestamp [nullable],
        last_error: text [nullable],
        last_error_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ticket_github_integrations_guildId_fkey",
    },
}
