// The words of the questions, in French and in English.

/** From the most precise to the widest: « 3 mois » before « mois ». */
export const PERIODS = [
  ['1', /\b(aujourd'?hui|24 ?h(eures)?|today|hier|yesterday)\b/],
  ['90', /\b(3 mois|90 (derniers )?(jours|days)|trimestre|quarter|3 months|three months)\b/],
  ['365', /\b(365 (jours|days)|12 mois|cette annee|1 an|l'annee|this year|last year|past year)\b/],
  ['7', /\b(7 (derniers )?(jours|days)|cette semaine|la semaine|semaine derniere|this week|last week|past week)\b/],
  ['30', /\b(30 (derniers )?(jours|days)|ce mois( ci)?|le mois|mois dernier|this month|last month|past month)\b/],
];

export const METRICS = [
  ['netJoins', /\b(solde|net|croissance|growth)\b/],
  ['left', /\b(depart\w*|parti\w*|quitte\w*|left|leave\w*|leavers?|quit)\b/],
  ['joined', /\b(arrive\w*|rejoint\w*|inscri\w*|nouveaux?|join\w*|new (members?|users?|people)|newcomers?|newbies?)\b/],
  ['voiceMinutes', /\b(vocal\w*|voix|voice|appels?|calls?)\b/],
  ['activeMembers', /\b(actifs?|active|connectes?)\b/],
  ['messages', /\b(messages?|ecrit\w*|parle\w*|bavard\w*|discut\w*|posts?|chat|talk\w*|speak\w*|writ\w*|typed?)\b/],
];

export const STOP = new Set(
  ('a au aux avec ce ces cette combien comment dans de des du elle en est et il ils j je la le les leur ma mes mon montre moi nos notre on ou par pas plus pour qu que quel quelle quels quelles qui quoi sa ses son sont sur ta te tes ton tu un une y ' +
    'the of in on to is are how many much show me my who what which most').split(' '),
);

export const KEYWORDS = {
  overview: 'apercu resume general sante serveur vue ensemble overview accueil tableau de bord dashboard global bilan chiffres cles kpi stats statistiques home summary activity status report health doing',
  messages: 'messages ecrit bavards actifs chat discussion posts publications textes ecriture conversations volume traffic activity texts typing written writing chatting talking busiest conversation',
  voice: 'vocal voix voice temps heures salons vocaux appel appels call calls micro stage conference duree connexion vc talking hours minutes meeting spent',
  live: 'direct maintenant en ligne temps reel live connectes presents actuellement cours online now right currently present connected today',
  compare: 'comparer comparaison roles contre versus difference ecart vs entre grades groupes compare compared comparison gap groups',
  heatmap: 'heures horaire creneau pic quand jour chaleur heatmap heure pointe affluence moment meilleur horaires fuseau matin soir nuit week end weekend jours semaine best time peak hours hour busiest quietest times schedule slot slots day days night morning evening weekday',
  pulse: 'sante score pulse indice note forme bien se porte etat health rating wellbeing doing',
  weekly: 'semaine hebdomadaire evolution weekly hebdo bilan derniere comparaison week recap summary',
  commands: 'commandes slash utilisees commands bot commande utilisation outils usage command used',
  members: 'membres classement top qui actifs personnes utilisateurs gens joueurs ranking leaderboard people',
  engagement: 'engagement reviennent fidelite retention dau mau participation retour regulier quotidien hebdomadaire mensuel stickiness fidelisation engaged returning loyalty daily weekly monthly',
  lifecycle: 'cycle de vie fideles endormis silencieux nouveaux segments profils types reactives declin lifecycle loyal dormant silent regulars newcomers casual',
  concentration: 'concentration repartition dependance minorite gini top 10 poignee monopole dominants equilibre distribution dependence handful dominate balanced',
  'reaction-roles': 'roles par reaction boutons',
  interactions: 'reseau interactions qui parle avec qui reponses mentions echanges conversations duo paires liens isoles network replies pairs isolated talking with',
  social: 'social amis duos influence friends',
  'server-tags': 'tags de serveur badge guilde',
  boosts: 'boosts boosters niveau nitro boost booster avantages premium boosting perks tier',
  ghosts: 'fantomes inactifs jamais ecrit silencieux ghost lurkers lurker observateurs spectateurs muets ghosts inactive silent never wrote writes spectators',
  growth: 'arrivees departs croissance membres gagnes perdus invitations recrutement recrues evolution gain perte net solde invite lien invitation nouveaux growth joined joins left leavers leaving departures arrivals invites gained lost newcomers',
  funnel: 'parcours entonnoir verification premier message onboarding integration accueil bienvenue activation conversion premiers pas funnel welcome first',
  cohorts: 'cohorte retention restent apres un mois cohortes fidelite arrivee reste cohort cohorts stay stayed after joining',
  churn: 'risque depart partir perdre churn abandon fuite desertion partants risk leaving leave quit',
  channels: 'salons categories channels tous salon canaux textuels rooms channel text',
  responses: 'mention mentions ping pings everyone here role annonce effet impact departs boost temps de reponse sans reponse questions attente reactivite delai rapidite latence repondre response responses reply replies answer answers unanswered waiting delay speed latency',
  'channel-health': 'salons morts perte de vitesse sante surveiller inactifs mort vide calme ralenti declin sature surcharge dead quiet slowing declining saturated overloaded unhealthy watch',
  content: 'contenu forme types de messages images medias fichiers pieces jointes liens embeds videos content media files attachments links',
  emojis: 'emojis emoticones reactions emoji smileys reaction react unicode custom reacted',
  stickers: 'stickers autocollants sticker',
  gifs: 'gif gifs tenor giphy animes memes meme animation animated',
  sites: 'sites liens domaines youtube urls url partage externe links link domains websites shared external',
  formatting: 'mise en forme gras reponses mentions markdown formatting bold replies',
  words: 'mots vocabulaire hausse tendances sujets termes expressions tendance populaire hashtag buzz words word vocabulary trending trends topics popular',
  moderation: 'sanctions bans avertissements moderation exclusions sanction sanctionner ban banni kick exclu mute timeout warn modo infractions banned kicked kicks muted timeouts warnings warned punishments moderators',
  'mod-advanced': 'moderation avancee recidive motifs repeat reoffenders recidivism reasons advanced',
  climate: 'climat ton toxicite emotions ambiance humeur sentiment joie colere tristesse insultes haine toxique positif negatif climate tone toxicity toxic mood anger joy insults hate positive negative',
  staff: 'staff equipe annuaire moderateurs activite admins admin modos modo benevoles team mods moderators volunteers directory',
  performance: 'performance staff reactivite reactivity responsiveness',
  tickets: 'tickets support demandes satisfaction ticket aide plainte reclamation resolution resolu help requests complaints resolved',
  website: 'site web visites visiteurs pages trafic audience vues communautaire website traffic visitors visits pageviews views',
  alerts: 'alertes prevenir seuil notification alerte notifier avertir declencheur regle alert alerts notify threshold trigger rule',
  reports: 'rapports resume programme envoi hebdomadaire rapport pdf export automatique digest report reports scheduled weekly email',
};

/** The words of the patterns above, from the most asked to the least: at a tie, the first wins. */
export const INTENT_WORDS =
  'messages message salons salon membres membre vocal vocaux voix voice semaine mois jours jour heures heure aujourdhui aujourd hui hier trimestre annee derniers dernier derniere ' +
  'departs depart parti partis quitte quittent arrivees arrivee arrive rejoint rejoignent inscrits nouveaux nouveau solde croissance actifs actif active ecrit ecrivent parle parlent bavards discute discussion ' +
  'meilleurs meilleur classement combien moins resume today yesterday week month year days last this quarter channels channel members member joined joins left leave growth';
