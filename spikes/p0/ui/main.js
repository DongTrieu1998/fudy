// Two animation frames after load: the first one is scheduled before the page is
// painted, the second one runs after that paint.
window.addEventListener('load', () => {
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      window.__TAURI__.core.invoke('ui_ready').catch(console.error);
    });
  });
});
