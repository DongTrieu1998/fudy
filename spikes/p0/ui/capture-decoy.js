const { invoke } = window.__TAURI__.core;
const input = document.querySelector('textarea');

window.addEventListener('focus', () => input.focus());
input.addEventListener('input', (event) => {
  // Only the letters that the test types itself.
  invoke('decoy_input', { data: event.data ?? '' }).catch(console.error);
  input.value = '';
});
window.addEventListener('load', () => {
  input.focus();
  invoke('decoy_ready').catch(console.error);
});
