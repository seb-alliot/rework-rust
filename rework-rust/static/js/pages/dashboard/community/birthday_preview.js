// The announcement as it will look on Discord, following the form as it is
// typed. Its words are replaced like the bot does (`birthdayPreview.ts`).
function start(preview) {
  const form = preview.closest('form');
  const part = (name) => preview.querySelector(`[data-part="${name}"]`);
  const [text, body, embed, image, wish] = ['text', 'body', 'embed', 'image', 'wish'].map(part);
  const { name, server, users, message: usualMessage, group: usualGroup } = preview.dataset;
  const words = [
    [/\{users\}/g, users],
    [/\{(user|utilisateur)\}/g, `@${name}`],
    [/\{(nom|displayName|pseudo|username)\}/g, name],
    [/\{(serveur|server)\}/g, server],
  ];

  const typed = (field, is = '=') => [...form.querySelectorAll(`[name${is}"${field}"]`)].map(({ value }) => value).find((value) => value.trim());

  function draw() {
    const isGroup = preview.querySelector('[data-shows-group]').checked;
    // Without a main message, the bot picks a spare one.
    const template = isGroup ? typed('groupMessage') ?? usualGroup : typed('message') ?? typed('extra_message_', '^=') ?? usualMessage;
    const said = words.reduce((said, [word, value]) => said.replace(word, () => value), template);
    const hasEmbed = form.elements.embedEnabled.checked;
    const address = form.elements.imageUrl.value.trim();
    const hasImage = address.startsWith('https://');
    text.textContent = hasEmbed ? (isGroup ? users : `@${name}`) : said;
    body.textContent = said;
    body.hidden = !hasEmbed;
    embed.hidden = !hasEmbed && !hasImage;
    embed.style.setProperty('--embed-color', hasEmbed ? form.elements.embedColor.value : 'transparent');
    if (hasImage && image.src !== address) image.src = address;
    image.hidden = !hasImage;
    wish.hidden = !form.elements.wishButton.checked;
  }

  image.addEventListener('error', () => { image.hidden = true; });
  form.addEventListener('input', draw);
  form.addEventListener('change', draw);
  draw();
}

const startAll = (within) => within.querySelectorAll('[data-birthday-preview]').forEach(start);
startAll(document);
// A part of the page drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => startAll(target));
