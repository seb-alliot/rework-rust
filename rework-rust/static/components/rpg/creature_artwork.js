// `components/rpg/creature_artwork.html`: without a pick, the drawing is the one the
// name of the creature suggests, as the bot does it (`rpgArtwork.ts`).
// From the most precise family to the widest: the first that fits wins.
const FAMILIES = [
  [/\b(roi|seigneur|maitre|lord)\b.*\b(ombres?|shadows?)\b/, 'shadow-lord'],
  [/\b(roi|king|seigneur)\b.*\b(gobelin|goblin)/, 'goblin-king'],
  [/\b(reine|queen)\b.*(araignee|spider)|(araignee|spider).*\b(reine|queen)\b/, 'spider-queen'],
  [/\b(matriarche|reine|queen|dryade)\b.*(sylv|foret|forest)|\bdryad/, 'sylvan-queen'],
  [/gobelin|goblin|\borcs?\b/, 'goblin'],
  [/scorpion/, 'scorpion'],
  [/araignee|spider/, 'spider'],
  [/slime|gelee|\bblob\b/, 'slime'],
  [/chauve-souris|\bbats?\b/, 'bat'],
  [/vampire/, 'vampire'],
  [/\brats?\b|\bsouris\b|\bmouse\b/, 'rat'],
  [/sanglier|\bboar\b/, 'boar'],
  [/\bours\b|\bbear\b/, 'bear'],
  [/cerbere|cerberus/, 'cerberus'],
  [/loup-garou|lycanthrope|werewolf/, 'werewolf'],
  [/loup|wolf|\bwarg\b/, 'wolf'],
  [/\bguepe|\bwasp|\babeille|frelon|\bbee\b/, 'wasp'],
  [/corbeau|raven|\bcrow\b|vautour|\baigle\b/, 'raven'],
  [/champignon|mushroom|myconide/, 'mushroom'],
  [/phenix|phoenix/, 'phoenix'],
  [/hydre|hydra/, 'hydra'],
  [/basilic|basilisk|serpent|cobra|\bsnake\b/, 'basilisk'],
  [/kraken|pieuvre|poulpe|octopus/, 'kraken'],
  [/leviathan|devoreur|\bdes abysses\b/, 'leviathan'],
  [/chimere|chimera|manticore|\blion\b/, 'chimera'],
  [/harpie|harpy|sirene/, 'harpy'],
  [/minotaure?\b|taureau/, 'minotaur'],
  [/cyclop/, 'cyclops'],
  [/\btroll|\bogres?\b/, 'troll'],
  [/\byeti\b/, 'yeti'],
  [/titan.*(glace|givre|gel)|\b(givre|glace|frost|ice)\b|venu? du nord|vient du nord/, 'frost'],
  [/elementaire.*(feu|flamme|lave)|\b(feu|flamme|fire|cendres|lave)\b/, 'fire-spirit'],
  [/ondine|elementaire.*eau|\bwater\b|\bnaiade/, 'water-spirit'],
  [/gargouille|gargoyle/, 'gargoyle'],
  [/coloss/, 'colossus'],
  [/golem|titan|elementaire/, 'golem'],
  [/wyvern|vouivre/, 'wyvern'],
  [/dragon|\bdrake\b/, 'dragon'],
  [/ange\b.*dechu|\bdechu\b|fallen angel/, 'fallen-angel'],
  [/demon|diable|succube|\bdevil\b/, 'demon'],
  [/sorciere|\bwitch\b/, 'witch'],
  [/necromancien|necromancer|sorcier|mage noir/, 'necromancer'],
  [/faucheu|reaper|\bla mort\b/, 'reaper'],
  [/\bliche?s?\b/, 'lich-king'],
  [/squelette|skeleton/, 'skeleton'],
  [/goule|ghoul|zombie|mort-vivant/, 'ghoul'],
  [/banshee/, 'banshee'],
  [/spectre|fantome|ghost|\besprit\b/, 'ghost'],
  [/tisseu|parque|weaver/, 'weaver'],
  [/gardien|gatekeeper|sentinelle/, 'gatekeeper'],
  [/chevalier|knight/, 'black-knight'],
  [/meduse|medusa|gorgone?\b/, 'medusa'],
  [/mimique|\bmimic\b|\bcoffre\b/, 'mimic'],
  [/\bmomie|\bmummy\b|pharaon/, 'mummy'],
  [/epouvantail|scarecrow/, 'scarecrow'],
  [/bandit|voleur|brigand|assassin|pillard/, 'bandit'],
  [/sylv|\btreant|\bent\b/, 'sylvan'],
];
const UNKNOWN = 'shade';

function suggestedBy(name) {
  const key = name.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
  return FAMILIES.find(([pattern]) => pattern.test(key))?.[1] ?? UNKNOWN;
}

function start(box) {
  const field = document.getElementById(box.dataset.creatureArtwork);
  const optionOf = (value) => {
    const option = box.querySelector(`input[value="${value}"]`)?.closest('label');
    return { image: option.querySelector('img').src, label: option.querySelector('span').textContent };
  };
  function show() {
    const picked = box.querySelector('input:checked').value;
    const suggested = optionOf(suggestedBy(field?.value ?? ''));
    box.querySelector('[data-suggested-drawing]').src = suggested.image;
    const shown = picked ? optionOf(picked) : suggested;
    box.querySelector('[data-shown-drawing]').src = shown.image;
    box.querySelector('[data-shown-name]').textContent = picked ? shown.label : box.dataset.suggested.replace('{name}', () => suggested.label);
  }
  box.addEventListener('change', show);
  field?.addEventListener('input', show);
  show();
}

document.querySelectorAll('[data-creature-artwork]').forEach(start);
document.addEventListener('kotbo:added', ({ target }) => target.querySelectorAll('[data-creature-artwork]').forEach(start));
