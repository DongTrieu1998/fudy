import type { PaperOutline } from '../../api/layers';

/**
 * Returns the paper outline in CSS pixels relative to the viewport, excluding any shadow.
 * FUDY-55 replaces this with the curled-corner paper shape.
 */
export function paperOutline(paper: Element): PaperOutline {
  const { left, top, right, bottom } = paper.getBoundingClientRect();
  if (right <= left || bottom <= top) return [];
  return [
    [left, top],
    [right, top],
    [right, bottom],
    [left, bottom],
  ];
}

export function collectOutlines(root: ParentNode): PaperOutline[] {
  return Array.from(root.querySelectorAll('[data-layer-paper]'), paperOutline).filter(
    (outline) => outline.length > 0,
  );
}
