// `forms/image_file.html`: reads the picked image in the field, and shows it.
const contentOf = (file) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(reader.result);
  reader.onerror = reject;
  reader.readAsDataURL(file);
});

for (const part of document.querySelectorAll('[data-image-file]')) {
  const field = part.querySelector('[data-json]');
  const picker = part.querySelector('[type="file"]');
  const image = part.querySelector('img');
  const remove = part.querySelector('button');
  const show = () => {
    const content = JSON.parse(field.value);
    image.hidden = remove.hidden = !content;
    if (content) image.src = content;
    else image.removeAttribute('src');
    picker.nextElementSibling.textContent = content ? part.dataset.change : part.dataset.pick;
  };
  const changed = () => {
    show();
    field.dispatchEvent(new Event('change', { bubbles: true }));
  };
  picker.addEventListener('change', async () => {
    const [file] = picker.files;
    if (!file) return;
    field.value = JSON.stringify(await contentOf(file));
    // The same file can then be picked again once removed.
    picker.value = '';
    changed();
  });
  remove.addEventListener('click', () => {
    field.value = 'null';
    changed();
    picker.focus();
  });
  // A script that fills the field itself sends it `kotbo:filled`.
  field.addEventListener('kotbo:filled', show);
  show();
}
