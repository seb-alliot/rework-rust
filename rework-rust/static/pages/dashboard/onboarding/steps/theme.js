// What the server is for. The tree at the side is what that purpose would lay out,
// with what the server already has.
import { elementsFor } from 'kotbo/onboarding-mapping';
import { filled, onScreen } from 'kotbo/onboarding-screens';
import { server } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

onScreen('theme', (root) => {
  const tree = root.querySelector('[data-tree]');

  function row(model, { name, key, kind }) {
    const line = tree.querySelector(`template[data-${model}]`).content.cloneNode(true);
    const isThere = server.template.present.includes(key);
    line.querySelector('[data-name]').textContent = name;
    if (!isThere) line.querySelector('[data-already]').remove();
    line.firstElementChild.classList.toggle('is-there', isThere);
    const mark = line.querySelector('[data-mark]');
    if (mark) mark.textContent = kind === 'voice' ? '🔊' : '#';
    return line;
  }

  function drawTree() {
    const elements = elementsFor(server.template.plan, wizard.theme);
    const categories = elements.filter(({ kind }) => kind === 'category');
    const channelsOf = ({ key }) => elements.filter(({ parent }) => parent === key);
    tree.querySelector('[data-channels]').replaceChildren(...categories.flatMap((category) => [
      row('category', category),
      ...channelsOf(category).map((channel) => row('channel', channel)),
    ]));
    tree.querySelector('[data-tree-waiting]').hidden = categories.length > 0;

    const channels = categories.flatMap(channelsOf);
    const count = channels.filter(({ key }) => server.template.present.includes(key)).length;
    const already = tree.querySelector('[data-already-count]');
    already.hidden = wizard.kind !== 'existing' || !count;
    already.textContent = filled(already.dataset.text, { count, total: channels.length });
  }

  return {
    redraw() {
      for (const card of root.querySelectorAll('[data-picks]')) card.setAttribute('aria-pressed', String(card.dataset.picks === wizard.theme));
      drawTree();
    },
    actions: {
      picks: ({ dataset: { picks } }) => wizard.answer({ theme: picks }),
      continues: () => {
        wizard.answer({ theme: wizard.theme });
        wizard.complete('theme');
      },
    },
  };
});
