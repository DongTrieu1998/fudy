// The webview opens a browser's context menu (reload, print...) and Tauri's builder has no
// switch for it, so the page cancels it. On Windows, Rust turns off the browser shortcuts.

/**
 * Cancels the webview's context menu, except in a development build. Returns a function that
 * removes the block.
 */
export function blockContextMenu({ isDev }: { isDev: boolean }): () => void {
  const onContextMenu = (event: MouseEvent) => {
    if (!isDev) event.preventDefault();
  };

  // Capture phase, so a component that stops propagation cannot let the menu through.
  window.addEventListener('contextmenu', onContextMenu, true);

  return () => {
    window.removeEventListener('contextmenu', onContextMenu, true);
  };
}
