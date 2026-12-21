// The channel of the alerts goes in both writes: each one saves it.
const [sent, picked] = ['input', 'select'].map((kind) => document.querySelector(`#alert-settings ${kind}[name="discordChannel"]`));
picked.addEventListener('change', () => { sent.value = picked.value; });
