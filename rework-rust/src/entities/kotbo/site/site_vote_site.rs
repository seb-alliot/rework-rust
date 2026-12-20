use runique::prelude::*;

// Site de classement sur lequel les membres votent pour le serveur. La clé de
// vérification et le secret de webhook sont chiffrés (secretBox).
model! {
    SiteVoteSite,
    table: "site_vote_sites",
    pk: id => Pk,
    {
        site_id: Pk [required],
        guild_id: text [required],

        provider: text [required],
        label: text [required],
        vote_url: text [required],
        verification_key: text [nullable],
        webhook_secret: text [nullable],
        cooldown_hours: int [default: 24],
        sort_order: int [default: 0],
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: CommunitySite via site_id [cascade],
        has_many: SiteVote via vote_site_id as votes,
    },
    meta: {
        indexes: [(guild_id)],
    },
}
