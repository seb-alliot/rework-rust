// The light and dark button of `/dev/components`. Nothing is kept.
document.getElementById('theme-switch').addEventListener('click', () => {
  document.documentElement.classList.toggle('dark');
});
