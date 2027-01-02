import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { Paper } from './Paper';

interface ObserverRecord {
  target: Element;
  callback: ResizeObserverCallback;
  observer: ResizeObserver;
}

class FakeResizeObserver implements ResizeObserver {
  static records: ObserverRecord[] = [];

  private readonly callback: ResizeObserverCallback;
  private observed = new Set<Element>();

  constructor(callback: ResizeObserverCallback) {
    this.callback = callback;
  }

  observe(target: Element): void {
    this.observed.add(target);
    FakeResizeObserver.records.push({ target, callback: this.callback, observer: this });
  }

  unobserve(target: Element): void {
    this.observed.delete(target);
    FakeResizeObserver.records = FakeResizeObserver.records.filter(
      (record) => !(record.target === target && record.observer === this),
    );
  }

  disconnect(): void {
    for (const target of this.observed) {
      this.unobserve(target);
    }
  }

  static trigger(target: Element, width: number, height: number): void {
    const matching = FakeResizeObserver.records.filter((record) => record.target === target);
    const rect = {
      x: 0,
      y: 0,
      width,
      height,
      top: 0,
      right: width,
      bottom: height,
      left: 0,
      toJSON: () => ({}),
    } satisfies DOMRectReadOnly;
    const entry = {
      target,
      contentRect: rect,
      borderBoxSize: [],
      contentBoxSize: [],
      devicePixelContentBoxSize: [],
    } as unknown as ResizeObserverEntry;
    for (const record of matching) {
      record.callback([entry], record.observer);
    }
  }
}

beforeEach(() => {
  FakeResizeObserver.records = [];
  vi.stubGlobal('ResizeObserver', FakeResizeObserver);
  vi.stubGlobal('matchMedia', () => ({
    matches: false,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test('renders an empty svg at size 0 and fills in once ResizeObserver reports a size', () => {
  const { container } = render(<Paper noteId="note-1" color="cream" />);
  const svg = container.querySelector('svg.paper');
  expect(svg).not.toBeNull();
  if (!svg) {
    return;
  }

  expect(svg.children).toHaveLength(0);
  expect(svg.getAttribute('aria-hidden')).toBe('true');
  expect(svg.getAttribute('focusable')).toBe('false');
  expect(svg.getAttribute('data-color')).toBe('cream');

  act(() => {
    FakeResizeObserver.trigger(svg, 236, 200);
  });

  expect(svg.querySelector('defs')).not.toBeNull();
  expect(svg.querySelector('.paper-sheet')).not.toBeNull();
  expect(svg.querySelector('.paper-edge')).not.toBeNull();
});

test('gives two papers of the same note completely disjoint svg ids', () => {
  const { container } = render(
    <div>
      <Paper noteId="same-note" color="cream" />
      <Paper noteId="same-note" color="peach" />
    </div>,
  );
  const svgs = [...container.querySelectorAll('svg.paper')];
  expect(svgs).toHaveLength(2);

  for (const svg of svgs) {
    act(() => {
      FakeResizeObserver.trigger(svg, 236, 200);
    });
  }

  const first = svgs[0];
  const second = svgs[1];
  expect(first).toBeDefined();
  expect(second).toBeDefined();
  if (!first || !second) {
    return;
  }

  const idsA = new Set([...first.querySelectorAll('[id]')].map((el) => el.id));
  const idsB = new Set([...second.querySelectorAll('[id]')].map((el) => el.id));

  expect(idsA.size).toBeGreaterThan(0);
  expect(idsB.size).toBe(idsA.size);
  for (const id of idsA) {
    expect(idsB.has(id)).toBe(false);
  }
});

test('resolves every url(#id) reference to an id inside the same svg', () => {
  const { container } = render(<Paper noteId="note-refs" color="sage" />);
  const svg = container.querySelector('svg.paper');
  expect(svg).not.toBeNull();
  if (!svg) {
    return;
  }

  act(() => {
    FakeResizeObserver.trigger(svg, 236.5, 151.25);
  });

  const definedIds = new Set([...svg.querySelectorAll('[id]')].map((el) => el.id));
  const references = [...svg.innerHTML.matchAll(/url\(#([^)]+)\)/g)].map((match) => match[1]);

  expect(references.length).toBeGreaterThan(0);
  for (const refId of references) {
    expect(refId).toBeDefined();
    if (refId) {
      expect(definedIds.has(refId)).toBe(true);
    }
  }
});

test('updates data-color while keeping the same svg DOM node', () => {
  const { container, rerender } = render(<Paper noteId="note-color" color="powder" />);
  const svgBefore = container.querySelector('svg.paper');
  expect(svgBefore).not.toBeNull();
  if (!svgBefore) {
    return;
  }
  expect(svgBefore.getAttribute('data-color')).toBe('powder');

  rerender(<Paper noteId="note-color" color="ivory" />);
  const svgAfter = container.querySelector('svg.paper');
  expect(svgAfter).toBe(svgBefore);
  expect(svgAfter?.getAttribute('data-color')).toBe('ivory');
});
