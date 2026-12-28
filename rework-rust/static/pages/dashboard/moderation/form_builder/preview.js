// The form as it is answered: its look, its sections and its questions.
import { onPage } from 'kotbo/page';

/** Where it is shown, on the page of now. */
let root;
const own = new CSSStyleSheet();
document.adoptedStyleSheets.push(own);

onPage('#form-preview', (part) => {
  root = part;
  own.replaceSync('');
});

/** `Option {number}` with the place of a thing, the first being 1. */
export const numbered = (text, at) => text.replace('{number}', at + 1);

const part = (selector) => root.querySelector(selector);
const colorOr = (color, usual) => (color && CSS.supports('color', color) ? color : usual);
const fresh = (name) => document.getElementById(`preview-${name}`).content.firstElementChild.cloneNode(true);

function write(element, text) {
  element.textContent = text ?? '';
  element.hidden = !text;
}

function draw(element, properties) {
  for (const [name, value] of Object.entries(properties)) {
    if (value) element.style.setProperty(name, value);
    else element.style.removeProperty(name);
  }
}

function showImage(image, frame, address) {
  const isShown = /^https:\/\//.test(address ?? '');
  frame.hidden = !isShown;
  if (isShown && image.getAttribute('src') !== address) image.src = address;
}

function drawLook({ headerColor, theme, customCss, name, description }) {
  const header = colorOr(headerColor, '#6366f1');
  const [background, card, text] = ['backgroundColor', 'cardColor', 'textColor'].map((key) => colorOr(theme[key]));
  const font = theme.fontFamily && `${JSON.stringify(theme.fontFamily)}, system-ui, sans-serif`;
  const radius = theme.borderRadius === undefined ? '' : `${theme.borderRadius}px`;
  draw(root, {
    '--form-color': colorOr(theme.accentColor, header),
    '--form-header': header,
    '--form-bg': background,
    '--form-card': card,
    '--form-text': text,
    '--form-font': font,
    '--form-radius': radius,
    'background': background,
    'color': text,
    'font-family': font,
  });
  root.classList.toggle('is-glass', Boolean(theme.glass));
  showImage(part('.pf-banner img'), part('.pf-banner'), theme.bannerUrl);
  showImage(part('.pf-logo'), part('.pf-logo'), theme.logoUrl);
  part('h1').textContent = name;
  write(part('[data-description]'), description);
  write(part('[data-welcome]'), theme.welcomeText);
  // Nested, the CSS of the server reaches the form only.
  own.replaceSync(customCss.trim() ? `.pf-scope{${customCss}}` : '');
}

function choice(type, name, label) {
  const line = document.createElement('label');
  line.append(Object.assign(document.createElement('input'), { type, name }), Object.assign(document.createElement('span'), { textContent: label }));
  return line;
}

const cell = (tag, ...content) => {
  const made = document.createElement(tag);
  made.append(...content);
  return made;
};

function drawGrid(shown, { id, type, rows = [], columns = [] }, words) {
  shown.querySelector('thead tr').append(...columns.map(({ label }) => cell('th', label)));
  shown.querySelector('tbody').append(...rows.map((row) => cell('tr', cell('th', row.label), ...columns.map(({ label }) => {
    const field = Object.assign(document.createElement('input'), { type: type === 'checkbox_grid' ? 'checkbox' : 'radio', name: `${id}_${row.id}` });
    field.ariaLabel = words.fb_grid_cell.replace('{row}', row.label).replace('{col}', label);
    return cell('td', field);
  }))));
}

function drawScale(shown, { id, scaleMin = 1, scaleMax = 5, scaleMinLabel, scaleMaxLabel }) {
  const [low, high] = shown.querySelectorAll('small');
  write(low, scaleMinLabel);
  write(high, scaleMaxLabel);
  const count = Math.max(0, scaleMax - scaleMin + 1);
  shown.querySelector('div').append(...Array.from({ length: count }, (_, at) => choice('radio', id, scaleMin + at)));
}

function drawQuestion(question, words) {
  const { id, type, label, description, required, placeholder, options = [] } = question;
  const isHeading = type === 'section_header';
  const shown = fresh(isHeading ? 'heading' : 'question');
  write(shown.querySelector('p'), description);
  if (isHeading) {
    shown.querySelector('h3').textContent = label;
    return shown;
  }
  shown.querySelector('b span').textContent = label;
  shown.querySelector('b i').hidden = !required;
  for (const one of shown.querySelectorAll('[data-for]')) if (!one.dataset.for.split(' ').includes(type)) one.remove();
  const field = shown.querySelector(':is(input, textarea, select)[data-for]');
  if (field) field.ariaLabel = label;
  if (field && 'placeholder' in field) field.placeholder = placeholder ?? '';
  if (type === 'dropdown') field.append(...options.map((option) => new Option(option)));
  if (type === 'multiple_choice' || type === 'checkboxes') shown.querySelector('.preview-choices').append(...options.map((option) => choice(type === 'checkboxes' ? 'checkbox' : 'radio', id, option)));
  if (type === 'linear_scale') drawScale(shown.querySelector('.preview-scale'), question);
  if (type.endsWith('_grid')) drawGrid(shown, question, words);
  return shown;
}

function drawSection({ title, description }) {
  const shown = fresh('section');
  shown.querySelector('h2').textContent = title;
  write(shown.querySelector('p'), description);
  return shown;
}

/** Shows `form` in place of what is edited, or puts it away. */
export function showPreview(form, words) {
  drawLook(form);
  part('.form-preview__questions').replaceChildren(...form.sections.flatMap((section, at) => [
    ...at ? [drawSection(section)] : [],
    ...form.fields.filter(({ sectionIndex }) => sectionIndex === at).map((question) => drawQuestion(question, words)),
  ]));
  root.hidden = false;
}
export const hidePreview = () => { root.hidden = true; };
