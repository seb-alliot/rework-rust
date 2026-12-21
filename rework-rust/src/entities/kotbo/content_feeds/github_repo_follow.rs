use runique::prelude::*;

// Dépôt GitHub suivi : commits d'une branche, releases, pull requests et issues.
model! {
    GithubRepoFollow,
    table: "github_repo_follows",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // `owner/repo` en minuscules : sert de clé de dédoublonnage entre serveurs.
        repo: text [required],
        // Branche des commits ; null = branche par défaut du dépôt.
        branch: text [nullable],

        discord_channel_id: text [nullable],
        mention: text [nullable],

        notify_commits: bool [default: true],
        notify_releases: bool [default: true],
        notify_pull_requests: bool [default: false],
        notify_issues: bool [default: false],

        // Message personnalisé par type d'événement (variables [title] / [channel] / [url])
        commit_message: text [nullable],
        release_message: text [nullable],
        pull_request_message: text [nullable],
        issue_message: text [nullable],

        // Dernier élément vu par type : null tant que le premier passage n'a pas
        // posé la référence, pour ne pas annoncer tout l'historique à l'ajout.
        last_commit_sha: text [nullable],
        last_release_id: text [nullable],
        last_pull_number: int [nullable],
        last_issue_number: int [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "github_repo_follows_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, repo) as "github_repo_follows_guildId_repo_key",
        ],
        indexes: [
            (repo) as "github_repo_follows_repo_idx",
        ],
    },
}
