// The rules to publish, ticked and written again in place. The preview shows them after
// those the server has: they are published together.
import { drawPreview } from 'kotbo/onboarding-live-preview';
import { celebrateStep } from 'kotbo/onboarding-rewards';
import { attempt, filled, onScreen } from 'kotbo/onboarding-screens';
import { sendForm } from 'kotbo/onboarding-server';
import { wizard } from 'kotbo/onboarding-wizard';

onScreen('rules', (root) => {
  const box = root.querySelector('[data-rules]');
  const said = JSON.parse(box.dataset.said);
  const kept = [...box.querySelectorAll('[data-kept]')].map(({ dataset }) => JSON.parse(dataset.kept));
  const articles = [...box.querySelectorAll('[data-article]')];
  const main = root.querySelector('[data-does="continues"]');
  /** The one being written again. */
  let editing = null;

  const tickOf = (article) => article.querySelector('[data-is-ticked]');
  const read = (article, name) => article.querySelector(`[data-${name}]`).value;
  const ticked = () => articles.filter((article) => !tickOf(article).disabled);

  function drawArticle(article) {
    const part = (name) => article.querySelector(`[data-${name}]`);
    const isTicked = !tickOf(article).disabled;
    const isEditing = editing === article;
    const [title, text] = [read(article, 'title'), read(article, 'text')];
    article.classList.toggle('is-ticked', isTicked);
    const tick = article.querySelector('[data-does="toggles"]');
    tick.setAttribute('aria-pressed', String(isTicked));
    tick.setAttribute('aria-label', filled(isTicked ? said.onb_rules_remove_aria : said.onb_rules_add_aria, { title }));
    article.querySelector('[data-does="edits"]').hidden = !isTicked;
    part('edit-label').textContent = isEditing ? said.obx_ru_done : said.obx_ru_edit;
    part('fields').hidden = !isEditing;
    part('title-shown').textContent = title;
    part('text-shown').textContent = text;
    part('text-shown').hidden = isEditing;
  }

  function mainLabel(count) {
    if (count) return filled(kept.length ? said.onb_rules_add_count : said.onb_rules_publish_count, { count });
    return kept.length ? said.onb_rules_publish : said.obx_continue;
  }

  function redraw() {
    articles.forEach(drawArticle);
    const chosen = ticked();
    const fields = [
      ...kept,
      ...chosen.map((article) => ({ name: `${article.dataset.emoji} ${read(article, 'title')}`, value: read(article, 'text') })),
    ];
    root.querySelector('[data-published]').hidden = !fields.length;
    root.querySelector('[data-publishes-nothing]').hidden = fields.length > 0;
    drawPreview(root, { color: wizard.answers.panelColor ?? box.dataset.usualColor, text: box.dataset.description, fields });
    main.querySelector('.onboarding-action__label').textContent = mainLabel(chosen.length);
    main.disabled = chosen.some((article) => !read(article, 'title').trim() || !read(article, 'text').trim());
  }

  box.addEventListener('input', redraw);

  return {
    redraw,
    actions: {
      toggles(button) {
        const tick = tickOf(button.closest('[data-article]'));
        tick.disabled = !tick.disabled;
        redraw();
      },
      edits(button) {
        const article = button.closest('[data-article]');
        editing = editing === article ? null : article;
        redraw();
      },
      async continues() {
        if (!ticked().length && !kept.length) {
          wizard.complete('rules');
          return;
        }
        const isDone = await attempt(async () => {
          await sendForm(box.querySelector('#onboarding-rules'));
          celebrateStep();
          wizard.complete('rules');
        }, said.onb_rules_save_failed);
        // `attempt` gave the button back, whatever is written.
        if (!isDone) redraw();
      },
    },
  };
});
