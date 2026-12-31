import { afterEach, expect, test, vi } from 'vitest';

import { blockContextMenu } from './block-context-menu';

let unblock: (() => void) | undefined;

afterEach(() => {
  unblock?.();
  document.body.replaceChildren();
});

/** Right-clicks an element and tells whether the menu was cancelled. */
function rightClick(target: Element = document.body): boolean {
  const event = new MouseEvent('contextmenu', { bubbles: true, cancelable: true, button: 2 });
  target.dispatchEvent(event);
  return event.defaultPrevented;
}

test('cancels the context menu in a release build', () => {
  unblock = blockContextMenu({ isDev: false });
  expect(rightClick()).toBe(true);
});

test('keeps the context menu in a development build', () => {
  unblock = blockContextMenu({ isDev: true });
  expect(rightClick()).toBe(false);
});

test('cancels even when a component stops propagation', () => {
  unblock = blockContextMenu({ isDev: false });
  const input = document.body.appendChild(document.createElement('input'));
  input.addEventListener('contextmenu', (event) => {
    event.stopPropagation();
  });
  expect(rightClick(input)).toBe(true);
});

test('still passes the event on to other listeners', () => {
  unblock = blockContextMenu({ isDev: false });
  const input = document.body.appendChild(document.createElement('input'));
  const onTarget = vi.fn();
  const onWindow = vi.fn();
  input.addEventListener('contextmenu', onTarget);
  window.addEventListener('contextmenu', onWindow);

  rightClick(input);

  window.removeEventListener('contextmenu', onWindow);
  expect(onTarget).toHaveBeenCalledOnce();
  expect(onWindow).toHaveBeenCalledOnce();
});
