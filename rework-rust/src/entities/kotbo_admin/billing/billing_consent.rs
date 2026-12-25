use runique::prelude::*;

// Consentement recueilli sur la page de paiement.
//
// Deux obligations distinctes tiennent dans une seule case à cocher, et c'est
// la raison d'être de cette table :
//
//   - l'acceptation des conditions générales de vente ;
//   - la demande d'exécution immédiate et la renonciation expresse au droit de
//     rétractation (art. L221-25 et L221-28 du code de la consommation), sans
//     laquelle Kotbo ne pourrait pas ouvrir les modules avant quatorze jours.
//
// Stripe n'a pas de champ dédié à la renonciation : c'est le texte
// d'accompagnement de la case qui la porte, et `session.consent.terms_of_service`
// qui atteste qu'elle a été cochée. Encore faut-il pouvoir le produire des mois
// plus tard - une renonciation qu'on ne sait pas retrouver ne vaut rien, et la
// session Stripe elle-même n'est pas un support durable dont nous soyons
// maîtres. D'où cette copie locale.
//
// Elle survit volontairement à tout : changement d'offre, résiliation, départ
// du bot, suppression du serveur. C'est une pièce probatoire, pas un état.
model! {
    BillingConsent,
    table: "billing_consents",
    columns: camelCase,
    // Session de paiement qui porte le consentement (`cs_...`). L'identité vient
    // de Stripe : rejouer le webhook ne crée pas un second enregistrement.
    pk: checkout_session_id => Pk,
    {
        // Serveur concerné. Null pour un cadeau acheté sans destinataire désigné :
        // au moment du paiement, personne ne sait encore qui en bénéficiera.
        guild_id: text [nullable],
        // Compte Discord qui a validé la commande. C'est lui qui a coché la case.
        discord_user_id: text [nullable],
        // Nature de l'achat : SUBSCRIPTION | GIFT. Le texte affiché diffère, et donc
        // la portée exacte de ce qui a été accepté.
        kind: text [required],
        // Version des CGV en vigueur au moment du clic. Sans elle, on saurait qu'un
        // client a accepté « les conditions » sans pouvoir dire lesquelles.
        document_version: text [required],
        // Horodatage de l'acceptation des CGV, tel que Stripe la rapporte. Null si
        // la case n'a pas été recueillie (session antérieure à la mise en place).
        terms_accepted_at: timestamp [nullable],
        // Renonciation à la rétractation. Portée par la même case : le texte affiché
        // couvre les deux, on les enregistre séparément pour pouvoir répondre
        // précisément à une réclamation.
        withdrawal_waived_at: timestamp [nullable],
        // Offre et périodicité concernées, recopiées pour l'auditabilité.
        plan: text [nullable],
        interval: text [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "billing_consents_guildId_createdAt_idx",
            (discord_user_id) as "billing_consents_discordUserId_idx",
        ],
    },
}
