// A file sent as text: `<input type="file" data-reads-in="file">` writes its
// content in the hidden field `file` of its form.
for (const picker of document.querySelectorAll('input[type="file"][data-reads-in]')) {
  picker.addEventListener('change', async () => {
    const [file] = picker.files;
    picker.form.elements[picker.dataset.readsIn].value = file ? await file.text() : '';
  });
}
