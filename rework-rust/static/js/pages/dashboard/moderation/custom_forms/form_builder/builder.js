// The form under edit. What it holds is kept here, saved two seconds after each
// change; `questions.js` draws a question, `preview.js` the form as it is answered.
import { notices } from 'kotbo/notices';
import { changeIn, drawParts, drawQuestion, writeIn } from 'kotbo/form-questions';
import { hidePreview, numbered, showPreview } from 'kotbo/form-preview';
import { onPage } from 'kotbo/page';

const SAVED_AFTER = 2000;
/** Beyond, a browser may refuse what is sent as the page is left. */
const LARGEST_LEFT = 50_000;

onPage('#form-builder', (root, signal) => {
  const words = JSON.parse(root.dataset.words);
  const uid = () => `f_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
  const part = (selector) => root.querySelector(selector);
  const parts = (selector) => [...root.querySelectorAll(selector)];

  const { structure, ...saved } = JSON.parse(root.dataset.form);
  const form = {
    ...saved,
    headerColor: structure.headerColor || '#6366f1',
    sections: structure.sections?.length ? structure.sections : [{ id: 'section_0', title: numbered(words.fb_section_default_title, 0), description: '' }],
    // One written before the form had sections is in the first.
    fields: (structure.fields ?? []).map((question) => ({ ...question, sectionIndex: question.sectionIndex ?? 0 })),
  };
  let active = 0;
  let edited = null;
  const context = () => ({ sections: form.sections, words, uid });
  const questionOf = (id) => form.fields.find((question) => question.id === id);

  // Saving

  let timer = 0;
  let isFailed = false;
  /** Asked with the button: what fails is then said over the page too. */
  let isSaid = false;
  const state = part('.form-builder__state');
  const button = part('[data-does="save"]');
  const sent = document.getElementById('form-content');

  function fillSent() {
    const { name, description, headerColor, sections, fields, theme, customCss } = form;
    const content = {
      name,
      description,
      structure: JSON.stringify({ ...structure, title: name, description, headerColor, sections, fields }),
      theme: Object.keys(theme).length ? JSON.stringify(theme) : '',
      custom_css: customCss,
    };
    for (const [key, value] of Object.entries(content)) sent.elements[key].value = value;
  }

  function setSaving(isOn) {
    button.disabled = isOn;
    button.querySelector('span').textContent = isOn ? words.fb_saving : words.fb_save;
  }

  // htmx sends one after the other, the last one winning (`hx-sync`).
  function save(isAsked) {
    clearTimeout(timer);
    timer = 0;
    isSaid = isAsked;
    setSaving(true);
    fillSent();
    sent.requestSubmit();
  }

  function whyOf({ responseText }) {
    try {
      return JSON.parse(responseText).error;
    } catch {
      return '';
    }
  }

  sent?.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
    isFailed = !successful;
    state.textContent = isFailed ? whyOf(xhr) || document.body.dataset.saveFailed : words.fb_saved_toast;
    if (isFailed && isSaid) notices.error(state.textContent);
    state.classList.toggle('is-failed', isFailed);
    setSaving(false);
  });
  // Said above: not by `swapped_forms.js`, for what is saved by itself.
  for (const type of ['htmx:responseError', 'htmx:sendError']) sent?.addEventListener(type, (event) => event.stopPropagation());

  /** The page being left: only a request of this kind outlives it. */
  function saveLeaving() {
    clearTimeout(timer);
    timer = 0;
    const body = new FormData(sent);
    const headers = { 'X-CSRF-Token': sent.elements.csrf_token.value, 'HX-Request': 'true' };
    fetch(sent.action, { method: 'POST', body, headers, keepalive: true }).catch(() => {});
  }

  function changed() {
    clearTimeout(timer);
    state.textContent = '';
    timer = setTimeout(save, SAVED_AFTER, false);
  }

  addEventListener('beforeunload', (event) => {
    let isLarge = false;
    if (timer) {
      fillSent();
      isLarge = [...new FormData(sent).values()].join('').length > LARGEST_LEFT;
      saveLeaving();
    }
    if (isFailed || isLarge) event.preventDefault();
  }, { signal });

  // Drawing

  const list = part('.form-questions');

  function drawFormKeys(from) {
    for (const field of parts('[data-form-key]')) if (field !== from) field.value = form[field.dataset.formKey];
  }

  function drawColor() {
    part('[data-header-color]').style.background = CSS.supports('color', form.headerColor) ? form.headerColor : '';
    for (const color of parts('[data-color]')) color.setAttribute('aria-pressed', color.dataset.color === form.headerColor);
    if (!form.theme.accentColor) part('[data-look="accentColor"]').value = form.headerColor;
  }

  function drawLook() {
    for (const field of parts('[data-look]')) {
      const { look, usual } = field.dataset;
      const value = form.theme[look];
      if (field.type === 'checkbox') field.checked = Boolean(value);
      else field.value = value ?? usual ?? '';
    }
    drawRadius();
  }

  function drawRadius() {
    part('[data-radius]').textContent = words.fb_border_radius.replace('{px}', form.theme.borderRadius ?? 12);
  }

  function drawSections() {
    const row = document.getElementById('form-section').content.firstElementChild;
    part('.form-sections').replaceChildren(...form.sections.map(({ title }, at) => {
      const fresh = row.cloneNode(true);
      const [pick, remove] = fresh.querySelectorAll('button');
      pick.textContent = title || numbered(words.fb_section_default_title, at);
      if (at === active) pick.setAttribute('aria-current', 'true');
      remove.hidden = form.sections.length === 1;
      return fresh;
    }));
    const head = part('.form-canvas__section');
    head.hidden = active === 0;
    for (const field of head.querySelectorAll('[data-section-key]')) field.value = form.sections[active][field.dataset.sectionKey] ?? '';
  }

  function edit(id) {
    edited = id;
    for (const card of list.children) card.classList.toggle('is-edited', card.dataset.question === id);
  }

  function drawQuestions() {
    const shown = form.fields.filter(({ sectionIndex }) => sectionIndex === active);
    list.replaceChildren(...shown.map((question) => drawQuestion(question, context())));
    part('.form-canvas__empty').hidden = shown.length > 0;
    edit(edited);
  }

  const cardOf = (id) => [...list.children].find((card) => card.dataset.question === id);

  // Changing

  function addQuestion(type) {
    const named = (word, count) => Array.from({ length: count }, (_, at) => numbered(words[word], at));
    const question = { id: uid(), type, sectionIndex: active, label: words.fb_question_default_title, required: false };
    if (['multiple_choice', 'checkboxes', 'dropdown'].includes(type)) question.options = named('fb_option_default', 2);
    if (type === 'linear_scale') Object.assign(question, { scaleMin: 1, scaleMax: 5, scaleMinLabel: '', scaleMaxLabel: '' });
    if (type.endsWith('_grid')) {
      question.rows = named('fb_row_default', 1).map((label) => ({ id: uid(), label }));
      question.columns = named('fb_col_default', 2).map((label) => ({ id: uid(), label }));
    }
    form.fields.push(question);
    edited = question.id;
    drawQuestions();
    showTools(false);
    const card = cardOf(question.id);
    card.querySelector('[data-key="label"]').select();
    card.scrollIntoView({ block: 'nearest' });
  }

  function duplicate(question) {
    const copy = structuredClone(question);
    copy.id = uid();
    copy.label += words.fb_question_copy_suffix;
    for (const rule of copy.logic ?? []) rule.fieldId = copy.id;
    form.fields.splice(form.fields.indexOf(question) + 1, 0, copy);
    edited = copy.id;
  }

  function remove(question) {
    form.fields.splice(form.fields.indexOf(question), 1);
  }

  function shift(question, by) {
    const near = form.fields.filter(({ sectionIndex }) => sectionIndex === question.sectionIndex);
    const target = near[near.indexOf(question) + by];
    if (!target) return;
    const [from, to] = [question, target].map((one) => form.fields.indexOf(one));
    form.fields[from] = target;
    form.fields[to] = question;
  }

  function removeSection(at) {
    form.sections.splice(at, 1);
    const after = (index) => (index > at ? index - 1 : index);
    form.fields = form.fields.filter(({ sectionIndex }) => sectionIndex !== at).map((question) => ({
      ...question,
      sectionIndex: after(question.sectionIndex),
      // A rule leads to a section, not to a place.
      ...question.logic && { logic: question.logic.filter(({ targetSectionIndex }) => targetSectionIndex !== at).map((rule) => ({ ...rule, targetSectionIndex: after(rule.targetSectionIndex) })) },
    }));
    active = Math.min(after(active), form.sections.length - 1);
  }

  function changeSection(does, at) {
    if (does === 'pick-section') active = at;
    else if (does === 'remove-section') removeSection(at);
    else form.sections.push({ id: uid(), title: numbered(words.fb_section_default_title, form.sections.length), description: '' });
    drawSections();
    drawQuestions();
    if (does !== 'pick-section') changed();
  }

  function changeQuestion(does, card, from) {
    const question = questionOf(card.dataset.question);
    if (changeIn(question, does, from, context())) {
      drawParts(card, question, context());
      if (does.startsWith('add-')) card.querySelector(`[data-list="${{ 'add-option': 'options', 'add-row': 'rows', 'add-column': 'columns', 'add-rule': 'logic' }[does]}"] > li:last-child :is(input, select)`)?.select?.();
      return changed();
    }
    if (does === 'duplicate') duplicate(question);
    else if (does === 'remove') remove(question);
    else shift(question, does === 'up' ? -1 : 1);
    drawQuestions();
    cardOf(question.id)?.querySelector(`[data-does="${does}"]`).focus();
    changed();
  }

  function showTools(isOn) {
    root.classList.toggle('has-tools', isOn);
    part('[data-does="open-tools"]').setAttribute('aria-expanded', isOn);
  }

  function showForm(isOn) {
    root.hidden = !isOn;
    if (isOn) hidePreview();
    else showPreview(form, words);
    scrollTo(0, 0);
  }

  document.getElementById('form-preview').addEventListener('click', ({ target }) => {
    if (target.closest('[data-does="edit"]')) showForm(true);
  });

  root.addEventListener('click', ({ target }) => {
    const card = target.closest('[data-question]');
    if (card && card.dataset.question !== edited) edit(card.dataset.question);
    const from = target.closest('button');
    if (!from) return;
    const { does, color, addsKind } = from.dataset;
    if (color) {
      form.headerColor = color;
      drawColor();
      changed();
    } else if (addsKind) {
      addQuestion(addsKind);
      changed();
    } else if (does === 'save') save(true);
    else if (does === 'preview') showForm(false);
    else if (does?.endsWith('-tools')) showTools(does === 'open-tools');
    else if (does?.endsWith('-section')) changeSection(does, from.closest('li') && [...from.closest('ul').children].indexOf(from.closest('li')));
    else if (does && card) changeQuestion(does, card, from);
  });
  list.addEventListener('focusin', ({ target }) => edit(target.closest('[data-question]').dataset.question));
  addEventListener('keydown', ({ key }) => key === 'Escape' && showTools(false), { signal });

  function writeLook({ type, value, checked, dataset: { look } }) {
    const { theme } = form;
    if (type === 'checkbox') theme[look] = checked;
    else if (type === 'range') theme[look] = Number(value);
    else if (value) theme[look] = value;
    else delete theme[look];
    drawRadius();
  }

  root.addEventListener('input', ({ target }) => {
    const { formKey, sectionKey, look } = target.dataset;
    const card = target.closest('[data-question]');
    if (formKey) {
      form[formKey] = target.value;
      drawFormKeys(target);
    } else if (sectionKey) {
      form.sections[active][sectionKey] = target.value;
      part('.form-sections [aria-current]').textContent = form.sections[active].title || numbered(words.fb_section_default_title, active);
      // The rules name the sections.
      if (sectionKey === 'title') for (const one of list.children) drawParts(one, questionOf(one.dataset.question), context());
    } else if (look) writeLook(target);
    else if (card) writeIn(questionOf(card.dataset.question), target, card);
    else return;
    changed();
  });

  // Putting in order

  let dragged = null;
  const targetOf = ({ target }) => dragged && target.closest?.('[data-question]');
  const mark = (card) => {
    for (const one of list.children) one.classList.toggle('is-target', one === card && card !== dragged);
  };
  list.addEventListener('dragstart', (event) => {
    if (!event.target.matches?.('.form-question__grip')) return;
    dragged = event.target.closest('[data-question]');
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', '');
    event.dataTransfer.setDragImage(dragged, 0, 0);
  });
  list.addEventListener('dragover', (event) => {
    const card = targetOf(event);
    if (!card) return;
    event.preventDefault();
    mark(card);
  });
  list.addEventListener('drop', (event) => {
    const card = targetOf(event);
    if (!card) return;
    event.preventDefault();
    if (card === dragged) return;
    const [moved, target] = [dragged, card].map((one) => questionOf(one.dataset.question));
    const to = form.fields.indexOf(target);
    remove(moved);
    form.fields.splice(to, 0, moved);
    drawQuestions();
    changed();
  });
  list.addEventListener('dragend', () => {
    dragged = null;
    mark(null);
  });

  drawFormKeys();
  drawLook();
  drawColor();
  drawSections();
  drawQuestions();
  if (root.hidden) showForm(false);
});
