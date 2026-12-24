// `forms/image_file.html`: reads the picked image in the field, and shows it. A file
// with a name is sent as it is: the field then holds its type alone.
const contentOf = (file) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve(reader.result);
  reader.onerror = reject;
  reader.readAsDataURL(file);
});

const dressed = new WeakSet();
function dress(within) {
  for (const part of within.querySelectorAll('[data-image-file]')) {
    if (dressed.has(part)) continue;
    dressed.add(part);
    const field = part.querySelector('[data-json]');
    const picker = part.querySelector('[type="file"]');
    const image = part.querySelector('img');
    const remove = part.querySelector('button');
    // Turned off by the server: the image it has isn't sent back.
    const isSentOnceChanged = field.disabled;
    const isSentAsFile = picker.name !== '';
    let picked;
    const show = () => {
      const content = picked ?? JSON.parse(field.value);
      image.hidden = remove.hidden = !content;
      if (content) image.src = content;
      else image.removeAttribute('src');
      picker.nextElementSibling.textContent = content ? part.dataset.change : part.dataset.pick;
    };
    const changed = () => {
      show();
      if (isSentOnceChanged) field.disabled = field.value === field.defaultValue;
      field.dispatchEvent(new Event('change', { bubbles: true }));
    };
    picker.addEventListener('change', async () => {
      const [file] = picker.files;
      if (!file) return;
      const content = await contentOf(file);
      if (isSentAsFile) {
        picked = content;
        // What a browser writes for a file of a kind it doesn't know.
        field.value = JSON.stringify(file.type || 'application/octet-stream');
      } else {
        field.value = JSON.stringify(content);
        // The same file can then be picked again once removed.
        picker.value = '';
      }
      changed();
    });
    remove.addEventListener('click', () => {
      field.value = 'null';
      picked = undefined;
      picker.value = '';
      changed();
      picker.focus();
    });
    // A script that fills the field itself sends it `kotbo:filled`.
    field.addEventListener('kotbo:filled', show);
    show();
  }
}
dress(document);
document.addEventListener('kotbo:added', ({ target }) => dress(target));
