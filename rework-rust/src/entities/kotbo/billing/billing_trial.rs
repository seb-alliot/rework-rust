use runique::prelude::*;

// Essai gratuit consommé.
//
// La règle commerciale est « un essai, une fois » - et la question est : une
// fois *pour qui* ? Deux garde-fous cohabitent ici, parce qu'ils ferment deux
// portes différentes :
//
//   - `discordUserId` (clé primaire) : une personne ne peut pas enchaîner les
//     essais en créant un serveur neuf à chaque fois.
//   - `guildId` (unique) : un serveur ne peut pas enchaîner les essais en
//     faisant cliquer chacun de ses administrateurs à tour de rôle.
//
// La ligne est posée **avant** la redirection vers Stripe : c'est elle qui
// réserve l'essai, et son unicité qui rend la réservation atomique - deux
// clics simultanés ne peuvent pas ouvrir deux essais. Si le paiement est
// abandonné, `checkout.session.expired` la supprime et l'essai redevient
// disponible : ouvrir la page Stripe puis fermer l'onglet ne doit rien coûter.
model! {
    BillingTrial,
    table: "billing_trials",
    columns: camelCase,
    // Utilisateur Discord qui a déclenché l'essai.
    pk: discord_user_id => Pk,
    {
        // Serveur qui en bénéficie.
        guild_id: text [required, unique],
        // Offre et périodicité choisies au moment du clic. Purement informatif :
        // l'offre réellement servie reste celle du prix Stripe souscrit.
        plan: text [required],
        interval: text [required],
        // Session de paiement qui porte la réservation. Sert à retrouver la ligne
        // quand Stripe annonce que la session a expiré sans être payée. Null pendant
        // le court instant qui sépare la réservation de la réponse de Stripe : la
        // ligne est posée d'abord, sans quoi deux clics simultanés ouvriraient deux
        // essais avant que le premier ne soit enregistré.
        checkout_session_id: text [nullable, unique],
        // Abonnement issu de l'essai, renseigné quand la session aboutit. Une ligne
        // qui l'a encore à `null` est une réservation, pas un essai consommé.
        subscription_id: text [nullable],
        reserved_at: timestamp [auto_now],
        // Date de démarrage effectif de l'essai côté Stripe.
        started_at: timestamp [nullable],
        // Code de parrainage saisi : l'essai n'est offert qu'avec lui. Garde la
        // trace de qui a parrainé quel serveur.
        referral_code: text [nullable],
    },
    meta: {
        indexes: [
            (guild_id) as "billing_trials_guildId_idx",
            (referral_code) as "billing_trials_referralCode_idx",
        ],
    },
}
