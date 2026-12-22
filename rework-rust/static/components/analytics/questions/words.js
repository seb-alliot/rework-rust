// A free sentence searched in the statistics, without any language model: the
// period, the measure and the question « who / which channel » are spotted,
// then the views are ranked on their name and their synonyms. Misspelt words
// are first brought back to the known vocabulary. The words are those the
// members write: French and English.

export const normalize = (value) => value.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').trim();

const splitWords = (value) => value.split(/[\s›>/'(),.:;-]+/).filter(Boolean);

export function editDistance(a, b) {
  const row = Array.from({ length: b.length + 1 }, (_, i) => i);
  let before = [];
  for (let i = 1; i <= a.length; i += 1) {
    const above = [...row];
    let previous = row[0];
    row[0] = i;
    for (let j = 1; j <= b.length; j += 1) {
      const current = row[j];
      row[j] = Math.min(row[j] + 1, row[j - 1] + 1, previous + (a[i - 1] === b[j - 1] ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) row[j] = Math.min(row[j], before[j - 2] + 1);
      previous = current;
    }
    before = above;
  }
  return row[b.length];
}

/** How close `q` is to a word of `label`, a typo or two away; 0 when it isn't. */
function fuzzyScore(label, q) {
  if (q.length < 3) return 0;
  const tolerance = q.length >= 6 ? 2 : 1;
  const compact = q.replace(/[\s-]+/g, '');
  const words = splitWords(normalize(label));
  const candidates = [...words.map((word) => word.slice(0, q.length)), words.join('').slice(0, compact.length)];
  const best = Math.min(...candidates.map((word) => editDistance(compact, word.replace(/[\s-]+/g, ''))));
  return best <= tolerance ? 10 - best : 0;
}

/** From the most precise to the widest: « 3 mois » before « mois ». */
const PERIODS = [
  ['1', /\b(aujourd'?hui|24 ?h(eures)?|today|hier|yesterday)\b/],
  ['90', /\b(3 mois|90 (derniers )?(jours|days)|trimestre|quarter|3 months|three months)\b/],
  ['365', /\b(365 (jours|days)|12 mois|cette annee|1 an|l'annee|this year|last year|past year)\b/],
  ['7', /\b(7 (derniers )?(jours|days)|cette semaine|la semaine|semaine derniere|this week|last week|past week)\b/],
  ['30', /\b(30 (derniers )?(jours|days)|ce mois( ci)?|le mois|mois dernier|this month|last month|past month)\b/],
];

const METRICS = [
  ['netJoins', /\b(solde|net|croissance|growth)\b/],
  ['left', /\b(depart\w*|parti\w*|quitte\w*|left|leave\w*|leavers?|quit)\b/],
  ['joined', /\b(arrive\w*|rejoint\w*|inscri\w*|nouveaux?|join\w*|new (members?|users?|people)|newcomers?|newbies?)\b/],
  ['voiceMinutes', /\b(vocal\w*|voix|voice|appels?|calls?)\b/],
  ['activeMembers', /\b(actifs?|active|connectes?)\b/],
  ['messages', /\b(messages?|ecrit\w*|parle\w*|bavard\w*|discut\w*|posts?|chat|talk\w*|speak\w*|writ\w*|typed?)\b/],
];

const STOP = new Set(
  ('a au aux avec ce ces cette combien comment dans de des du elle en est et il ils j je la le les leur ma mes mon montre moi nos notre on ou par pas plus pour qu que quel quelle quels quelles qui quoi sa ses son sont sur ta te tes ton tu un une y ' +
    'the of in on to is are how many much show me my who what which most').split(' '),
);

const KEYWORDS = {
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
  responses: 'temps de reponse sans reponse questions attente reactivite delai rapidite latence repondre response responses reply replies answer answers unanswered waiting delay speed latency',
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
const INTENT_WORDS =
  'messages message salons salon membres membre vocal vocaux voix voice semaine mois jours jour heures heure aujourdhui aujourd hui hier trimestre annee derniers dernier derniere ' +
  'departs depart parti partis quitte quittent arrivees arrivee arrive rejoint rejoignent inscrits nouveaux nouveau solde croissance actifs actif active ecrit ecrivent parle parlent bavards discute discussion ' +
  'meilleurs meilleur classement combien moins resume today yesterday week month year days last this quarter channels channel members member joined joins left leave growth';

const VOCABULARY = [...new Set([INTENT_WORDS, ...Object.values(KEYWORDS), ...STOP, 'pourquoi serveur depuis entre past'].join(' ').split(/\s+/))];
const KNOWN = new Set(VOCABULARY);

/** « messsages » and « mesages » are the same: doubled letters don't count. */
const undouble = (word) => word.replace(/(.)\1+/g, '$1');

/** A misspelt word brought back to the closest known one; a short one, or one too far, stays as it is. */
function correct(word, titles) {
  if (word.length < 4 || KNOWN.has(word) || titles.has(word)) return word;
  let best = word;
  let bestDistance = (word.length >= 7 ? 2 : 1) + 1;
  for (const candidate of VOCABULARY) {
    if (candidate.length < 3 || Math.abs(candidate.length - word.length) > 2) continue;
    const distance = Math.min(editDistance(word, candidate), editDistance(undouble(word), undouble(candidate)));
    // At the same distance, the same first letter wins: typos are rare there.
    if (distance < bestDistance || (distance === bestDistance && best[0] !== word[0] && candidate[0] === word[0])) {
      best = candidate;
      bestDistance = distance;
    }
  }
  return best;
}

const MONTHS_FR = ['janvier', 'fevrier', 'mars', 'avril', 'mai', 'juin', 'juillet', 'aout', 'septembre', 'octobre', 'novembre', 'decembre'];
const MONTHS_EN = ['january', 'february', 'march', 'april', 'may', 'june', 'july', 'august', 'september', 'october', 'november', 'december'];
const MONTH_NAMES = [...MONTHS_FR, ...MONTHS_EN].join('|');
const monthIndex = (name) => Math.max(MONTHS_FR.indexOf(name), MONTHS_EN.indexOf(name));

const pad = (n) => String(n).padStart(2, '0');
const stamp = (d, endOfDay = false) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${endOfDay ? '23:59' : '00:00'}`;
const span = (from, to) => ({ start: stamp(from), end: stamp(to, true) });
/** Up to the last day of the month, today at most. */
const monthRange = (year, month, now) => {
  const last = new Date(year, month + 1, 0);
  return span(new Date(year, month, 1), last > now ? now : last);
};

/**
 * The periods no preset says: a month, a week or given days. `raw` is the
 * sentence normalized, before its spelling is corrected.
 */
export function parseRange(raw, now = new Date()) {
  const between = raw.match(new RegExp(`\\b(?:du|from(?: the)?|entre|between) (\\d{1,2})(?:er|st|nd|rd|th)? (?:au|to|and|et|a) (?:the )?(\\d{1,2})(?:er|st|nd|rd|th)?(?: (?:of )?(${MONTH_NAMES})(?: (20\\d\\d))?)?\\b`));
  if (between) {
    const [from, to] = [Number(between[1]), Number(between[2])];
    let year = between[4] ? Number(between[4]) : now.getFullYear();
    let month = between[3] ? monthIndex(between[3]) : now.getMonth();
    // With no month said, the days asked can't be in the future.
    if (!between[3] && new Date(year, month, to) > now) month -= 1;
    if (month < 0) { month = 11; year -= 1; }
    if (from >= 1 && from <= to && to <= new Date(year, month + 1, 0).getDate()) return span(new Date(year, month, from), new Date(year, month, to));
  }
  const named = raw.match(new RegExp(`(?:^| )(in |during |for |of |en |de |d'|au mois de |mois de )?(${MONTH_NAMES})(?: (20\\d\\d))?\\b`));
  // « may » is a verb too: it needs a preposition before.
  if (named && (named[2] !== 'may' || named[1])) {
    const month = monthIndex(named[2]);
    const year = named[3] ? Number(named[3]) : month <= now.getMonth() ? now.getFullYear() : now.getFullYear() - 1;
    return monthRange(year, month, now);
  }
  if (/\b(semaine derniere|la semaine passee|last week)\b/.test(raw)) {
    const monday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7) - 7);
    return span(monday, new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + 6));
  }
  if (/\b(mois dernier|le mois passe|last month)\b/.test(raw)) return monthRange(now.getFullYear(), now.getMonth() - 1, now);
  if (/\b(annee derniere|l'annee passee|last year)\b/.test(raw)) return span(new Date(now.getFullYear() - 1, 0, 1), new Date(now.getFullYear() - 1, 11, 31));
  if (/\b(hier|yesterday)\b/.test(raw)) {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    return span(day, day);
  }
  return null;
}

const ALERT_TRIGGER = /\b(previens( moi)?|prevenez( moi)?|alerte( moi)?|alertez( moi)?|notifie( moi)?|avertis( moi)?|alert me|notify me|warn me|let me know|tell me)\b/;
const ALERT_WHEN = /\b(si|quand|lorsque|des que|if|when|as soon as|once)\b/;

/**
 * « Tell me if the leaves exceed 10 a day »: the intent, the measure and the
 * threshold. Read in the sentence as written: correcting its spelling could
 * turn « know » into « now ».
 */
export function parseAlert(raw) {
  if (!ALERT_TRIGGER.test(raw) || !ALERT_WHEN.test(raw)) return null;
  const number = raw.match(/(\d+(?:[.,]\d+)?)/);
  const value = number ? Number(number[1].replace(',', '.')) : null;
  let condition = null;
  if (/\b(depass\w*|au dessus|plus de|exceed\w*|more than|above|over|atteint\w*|reach\w*)\b/.test(raw)) condition = 'above';
  else if (/\b(moins de|en dessous|sous|under|below|less than|fewer than)\b/.test(raw)) condition = 'below';
  else if (/\b(baiss\w*|chut\w*|diminu\w*|recul\w*|drop\w*|fall\w*|fell|decreas\w*|declin\w*)\b/.test(raw)) condition = 'drop_pct';
  else if (/\b(hauss\w*|augment\w*|monte\w*|grimp\w*|explos\w*|rise\w*|rose|increas\w*|grow\w*|spike\w*)\b/.test(raw)) condition = 'rise_pct';
  if (!condition) return null;
  const relative = condition === 'drop_pct' || condition === 'rise_pct';
  // An absolute threshold without a number means nothing; a variation without one is 30 %.
  if (value === null && !relative) return null;
  const threshold = Math.max(1, Math.min(relative ? 99 : 1_000_000, value ?? 30));
  const found = METRICS.find(([, pattern]) => pattern.test(raw))?.[0];
  const metric = /\b(sanction\w*|bans?|banned|bannis?)\b/.test(raw)
    ? 'sanctions'
    : /\b(sans reponse|unanswered|no repl\w*)\b/.test(raw)
      ? 'unansweredRate'
      : ({ messages: 'messages', voiceMinutes: 'voiceMinutes', activeMembers: 'activeMembers', joined: 'joins', left: 'leaves', netJoins: 'netJoins' })[found ?? 'messages'];
  const window = /\b(par heure|per hour|hourly|chaque heure)\b/.test(raw)
    ? 'hour'
    : /\b(par semaine|per week|weekly|hebdo\w*)\b/.test(raw)
      ? 'week'
      : /\b(par jour|per day|daily|quotidien\w*)\b/.test(raw)
        ? 'day'
        : relative ? 'week' : 'day';
  return { metric, condition, threshold, window };
}

const MEMBER_WORD = /(?:^|\s)(?:@|(?:de|d'|of|by|from|par|pour|for)\s+@?)([a-z0-9_.]{3,32})(?=\s|$)/;

/**
 * The name a sentence seems to point at (« messages de Léa »): a word neither
 * the vocabulary nor the names of the views know. The caller checks it against
 * the members before using it.
 */
export function memberMention(text, titles = new Set()) {
  const word = normalize(text).match(MEMBER_WORD)?.[1];
  if (!word || KNOWN.has(word) || titles.has(word) || STOP.has(word) || /^\d+$/.test(word)) return null;
  return word;
}

/**
 * The channel the sentence names (« dans #général », « sur le salon aide »). A
 * name alone isn't enough: « chat » or « annonces » are ordinary words too.
 */
export function channelMention(text, channels) {
  const flat = (value) => normalize(value).replace(/[-_]+/g, ' ').replace(/\s+/g, ' ');
  const q = flat(text);
  let best = null;
  for (const channel of channels) {
    const name = flat(channel.name).replace(/[^\p{L}\p{N} ]/gu, '').trim();
    if (name.length < 3 || (best && flat(best.name).length >= name.length)) continue;
    const pattern = new RegExp(`(?:#|\\b(?:dans|sur|in|on|salon|channel)(?: (?:le|la|les|the))?(?: (?:salon|channel))? #?)${name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?= |$|[?!.,;:])`);
    if (pattern.test(q)) best = channel;
  }
  return best;
}

/** `titles`: the words of the views shown, not to be « corrected ». */
export function parseStatQuery(text, titles = new Set(), now = new Date()) {
  const raw = normalize(text).replace(/[?!.,;:]/g, ' ').replace(/-/g, ' ').replace(/\s+/g, ' ').trim();
  let q = normalize(text)
    .replace(/[?!.,;:]/g, ' ')
    .replace(/-/g, ' ')
    .replace(/\s+/g, ' ')
    .replace(/[a-z]+/g, (word) => correct(word, titles))
    // « moi » is a real word: only what precedes it gives « mois » away.
    .replace(/\b(\d+|ce|le) moi\b/g, '$1 mois')
    .trim();
  const daily = /\b(par jour|chaque jour|quotidien\w*|journalier\w*|per day|a day|daily|each day)\b/;
  const perDay = daily.test(q);
  q = q.replace(daily, ' ');
  const whyAsk = /\b(pourquoi|why|cause\w*|raisons?|expliqu\w*)\b/;
  const why = whyAsk.test(q);
  q = q.replace(whyAsk, ' ');
  const versus = /\b(vs|versus|compar\w*|par rapport a?|contre)\b/;
  const compare = versus.test(q);
  let period = null;
  for (const [preset, pattern] of PERIODS) {
    if (!pattern.test(q)) continue;
    period = preset;
    q = q.replace(pattern, ' ');
    break;
  }
  if (!period) {
    // « 2 semaines », « 6 mois »: the smallest period offered that covers them.
    const custom = q.match(/\b(\d+) (jours?|days?|semaines?|weeks?|mois|months?|ans?|years?)\b/);
    if (custom) {
      const unit = custom[2];
      const span = Number(custom[1]) * (/^(sem|week)/.test(unit) ? 7 : /^(mois|month)/.test(unit) ? 30 : /^(an|year)/.test(unit) ? 365 : 1);
      period = ['1', '7', '30', '90', '365'].find((p) => Number(p) >= span) ?? '365';
      q = q.replace(custom[0], ' ');
    }
  }
  const metric = METRICS.find(([, pattern]) => pattern.test(q))?.[0] ?? null;
  const asksRank = /\b(qui|who|top|meilleurs?|le plus|les plus|most|classement|quel(le)?s? (salons?|membres?))\b/.test(q);
  const asksChannel = /\b(salons?|channels?)\b/.test(q);
  const rankMatch = q.match(/\btop (\d{1,3})\b|\b(\d{1,3}) (?:premiers?|meilleurs?|plus|best|most|first)\b|\b(\d{1,3}) ?(?:e|eme|er|st|nd|rd|th)\b|\b(?:les|le|the) (\d{1,3}) (?:membres?|members?|salons?|channels?|users?)\b/);
  const rankSize = rankMatch ? Number(rankMatch[1] ?? rankMatch[2] ?? rankMatch[3] ?? rankMatch[4]) : 0;
  const topN = rankSize >= 1 ? Math.min(25, rankSize) : null;
  const top = asksRank || topN ? (asksChannel ? 'channels' : 'members') : null;
  const words = q.split(/[\s']+/).filter((w) => w.length > 1 && !STOP.has(w));
  return { period, range: parseRange(raw, now), alert: parseAlert(raw), metric, top, topN, perDay, why, compare, words };
}

/** The words of the names of the views and of the categories. */
export function titleWords(views) {
  return new Set(views.flatMap((v) => normalize(`${v.title} ${v.section}`).split(/[\s']+/)));
}

/** The view each measure leads to. */
const METRIC_VIEW = {
  messages: 'messages', voiceMinutes: 'voice', activeMembers: 'members', joined: 'growth', left: 'growth', netJoins: 'growth',
};

/** Words that say a measure or a « who »: not enough to point at one view. */
const GENERIC = /^(salons?|channels?|membres?|members?|messages?|vocal\w*|voice|actifs?|active|activite|temps|time)$/;

/**
 * The view the question is about, or null when nothing is recognized. A view
 * named by its title (« commandes », « tickets ») comes before the measure;
 * the measure and the ranking come before mere synonyms.
 */
export function targetView(text, views) {
  const { metric, top, period, range, perDay, why, compare, words } = parseStatQuery(text, titleWords(views));
  const stems = words.filter((w) => w.length > 3 && !GENERIC.test(w)).map((w) => w.replace(/[sx]$/, ''));
  // Several titles may hold the word (the « health » of the channels or of the server): the ranking decides.
  const named = searchViews(text, views, views.length).find((v) => normalize(v.title).split(/[\s']+/).some((w) => !GENERIC.test(w) && stems.some((s) => w.startsWith(s))));
  if (named) return named.id;
  // Joins and leaves aren't ranked: « who left » stays a question of growth.
  if (top && metric !== 'joined' && metric !== 'left' && metric !== 'netJoins') return top;
  if (metric) return METRIC_VIEW[metric];
  return searchViews(text, views, 1)[0]?.id ?? (period || range || perDay || why || compare ? 'overview' : null);
}

/** The average, the highest day and the lowest; null under two days. */
export function summarizeDays(days) {
  if (days.length < 2) return null;
  const sorted = [...days].sort((a, b) => b.value - a.value);
  return { average: days.reduce((sum, d) => sum + d.value, 0) / days.length, best: sorted[0], low: sorted.at(-1) };
}

export function searchViews(text, views, limit = 6) {
  const { words } = parseStatQuery(text, titleWords(views));
  if (words.length === 0) return [];
  return views
    .map((view) => {
      const title = normalize(view.title);
      const known = `${title} ${normalize(view.section)} ${KEYWORDS[view.id] ?? ''}`.split(/[\s']+/);
      let total = 0;
      for (const word of words) {
        // « départ » must find « departs »: compared without the mark of the plural.
        const stem = word.length > 3 ? word.replace(/[sx]$/, '') : word;
        if (title.split(/\s+/).some((w) => w.startsWith(stem))) total += 30;
        else if (known.some((w) => w.startsWith(stem))) total += 20;
        else total += Math.max(0, ...known.map((label) => fuzzyScore(label, word)));
      }
      return { view, total };
    })
    .filter((r) => r.total > 0)
    .sort((a, b) => b.total - a.total)
    .slice(0, limit)
    .map((r) => r.view);
}
