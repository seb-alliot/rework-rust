use runique::prelude::*;

// Journal du tunnel : une ligne par franchissement d'étape.
//
// Seule table à fort volume de l'ensemble. Elle est purgée à treize mois
// (`ACQUISITION_EVENT_RETENTION_DAYS`) - treize et non douze, pour qu'une
// comparaison d'un mois à celui de l'année précédente ait encore ses deux
// termes. Ce qui doit survivre à cette purge vit dans `GuildLifecycle` ou dans
// les instantanés agrégés, qui ne portent aucun identifiant.
model! {
    AcquisitionEvent,
    table: "acquisition_events",
    columns: camelCase,
    pk: id => Pk,
    {
        // Étape franchie. Valeurs closes, cf. `ACQUISITION_STEPS` (@kotbo/contracts).
        // Un `String` plutôt qu'un `enum` Prisma : la liste bouge à chaque écran
        // ajouté au parcours, et une migration par étape rendrait le tunnel coûteux
        // à faire évoluer. La validation est faite à l'entrée, par `isAcquisitionStep`.
        step: text [required],

        // Serveur concerné. Null en amont du tunnel : une visite du site et un clic
        // sur « Ajouter » n'ont pas encore de serveur auquel se rattacher.
        guild_id: text [nullable],

        // Personne, pseudonymisée : HMAC-SHA256 de l'identifiant Discord avec un
        // secret d'instance. Jamais l'identifiant en clair - le hachage suffit à
        // compter des parcours distincts et à recoller les étapes d'une même
        // personne, sans constituer un fichier d'utilisateurs identifiés.
        actor_hash: text [nullable],

        // Visiteur anonyme, le temps de sa session. Relie les étapes de la landing
        // (« a lu les tarifs ») au clic d'invitation, jamais à un serveur ni à une
        // personne : `recordAcquisitionStep` ne l'écrit que sur une ligne sans
        // `guildId` ni `actorHash`. Purgé à trente jours. Ces deux règles maintiennent
        // la mesure dans l'exemption de consentement prévue par la CNIL.
        visitor_id: text [nullable],

        // Surface d'où vient le clic (`landing`, `docs`, `discord`, `dashboard`).
        source: text [nullable],
        // Campagne, quand il y en a une.
        campaign: text [nullable],
        // Emplacement précis du clic sur la landing (`hero`, `pricing`, `faq`…).
        // C'est ce champ qui répond à « quel bouton convertit », que le seul
        // `utm_source` ne permettait pas de distinguer.
        content: text [nullable],

        // Contexte de l'étape : étape d'onboarding visée, offre, périodicité,
        // montant, motif de départ, canal du référent. Jamais de contenu Discord.
        // En JSON parce que ce contexte diffère d'une étape à l'autre et qu'une
        // colonne par cas rendrait la table illisible.
        metadata: json_binary [nullable],

        occurred_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (step, occurred_at) as "acquisition_events_step_occurredAt_idx",
            (guild_id, occurred_at) as "acquisition_events_guildId_occurredAt_idx",
            (visitor_id) as "acquisition_events_visitorId_idx",
            (occurred_at) as "acquisition_events_occurredAt_idx",
        ],
    },
}
