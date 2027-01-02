import { STATE_LIFT, paperOutline } from '@fudy/paper';

import type { PaperOutline } from '../../api/layers';

/**
 * Returns the outline of the sheet that a note element shows, without its shadow, in CSS pixels
 * relative to the viewport.
 */
export function noteOutline(note: Element): PaperOutline {
  const { left, top, width, height } = note.getBoundingClientRect();
  const lift = note.getAttribute('data-state') === 'hover' ? STATE_LIFT.hover : STATE_LIFT.rest;
  return paperOutline({ width, height }, lift).map(([x, y]) => [x + left, y + top] as const);
}

export function collectOutlines(root: ParentNode): PaperOutline[] {
  return Array.from(root.querySelectorAll('[data-layer-paper]'), noteOutline).filter(
    (outline) => outline.length > 0,
  );
}
