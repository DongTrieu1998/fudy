import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { LayerNote as LayerNoteData } from '../../api/bindings';
import { layerFailed, layerNotes, layerReady, pressLayer, setLayerPapers } from '../../api/layers';
import { LayerNote } from './LayerNote';
import { NoteLayer } from './NoteLayer';
import { collectOutlines } from './outline';
import { createPaperSender } from './shape-sync';

vi.mock('../../api/layers');

const SAMPLE_NOTE: LayerNoteData = {
  id: 'note-1',
  x: 32,
  y: 40,
  width: 236,
  height: 180,
  color: 'cream',
  pinned: true,
};

function stubRect(
  element: Element,
  rect: { left: number; top: number; width: number; height: number },
) {
  vi.spyOn(element, 'getBoundingClientRect').mockReturnValue({
    x: rect.left,
    y: rect.top,
    left: rect.left,
    top: rect.top,
    right: rect.left + rect.width,
    bottom: rect.top + rect.height,
    width: rect.width,
    height: rect.height,
    toJSON: () => ({}),
  });
}

function stubRectFromStyle(element: HTMLElement) {
  stubRect(element, {
    left: Number.parseFloat(element.style.left),
    top: Number.parseFloat(element.style.top),
    width: Number.parseFloat(element.style.width),
    height: Number.parseFloat(element.style.height),
  });
}

/** Fake `matchMedia` that lets tests trigger a `devicePixelRatio` change event. */
function mockScaleMedia() {
  const listeners = new Set<EventListener>();
  const matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: true,
    media: query,
    onchange: null,
    addEventListener: (_type: string, listener: EventListener) => {
      listeners.add(listener);
    },
    removeEventListener: (_type: string, listener: EventListener) => {
      listeners.delete(listener);
    },
    addListener: vi.fn(),
    removeListener: vi.fn(),
    dispatchEvent: vi.fn(),
  }));
  Object.defineProperty(window, 'matchMedia', {
    configurable: true,
    writable: true,
    value: matchMedia,
  });
  return {
    matchMedia,
    triggerChange() {
      const current = Array.from(listeners);
      listeners.clear();
      for (const listener of current) {
        listener(new Event('change'));
      }
    },
  };
}

beforeEach(() => {
  vi.mocked(layerNotes).mockResolvedValue([SAMPLE_NOTE]);
  vi.mocked(setLayerPapers).mockResolvedValue(undefined);
  vi.mocked(pressLayer).mockResolvedValue(undefined);
  vi.mocked(layerReady).mockResolvedValue(undefined);
  vi.mocked(layerFailed).mockResolvedValue(undefined);
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((cb) => {
    cb(0);
    return 1;
  });
  vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(() => undefined);
  Object.defineProperty(window, 'devicePixelRatio', {
    configurable: true,
    writable: true,
    value: 1,
  });
});

afterEach(() => {
  vi.useRealTimers();
  cleanup();
  vi.restoreAllMocks();
});

describe('NoteLayer', () => {
  it('outlines exclude the shadow', () => {
    const { container } = render(<LayerNote note={SAMPLE_NOTE} />);
    const paper = container.querySelector('[data-layer-paper]');
    expect(paper).toBeInstanceOf(HTMLElement);
    if (!(paper instanceof HTMLElement)) return;
    expect(paper.style.left).toBe('32px');
    expect(paper.style.top).toBe('40px');
    expect(paper.style.width).toBe('236px');
    expect(paper.style.height).toBe('180px');
    stubRectFromStyle(paper);

    const outlines = collectOutlines(container);
    expect(outlines).toEqual([
      [
        [32, 40],
        [268, 40],
        [268, 220],
        [32, 220],
      ],
    ]);
  });

  it('does not overlap sends and ensures the latest state is sent last', async () => {
    let state = 1;
    const sent: number[] = [];
    const resolvers: (() => void)[] = [];
    const onError = vi.fn();

    const send = createPaperSender(() => {
      const current = state;
      sent.push(current);
      return new Promise<void>((resolve) => {
        resolvers.push(resolve);
      });
    }, onError);

    const firstRun = send();
    expect(sent).toEqual([1]);

    // Two updates while the first send is still in flight collapse into one trailing send.
    state = 2;
    void send();
    state = 3;
    void send();
    expect(sent).toEqual([1]);

    resolvers.shift()?.();
    await Promise.resolve();
    expect(sent).toEqual([1, 3]);

    resolvers.shift()?.();
    await firstRun;
    expect(onError).not.toHaveBeenCalled();
  });

  it('sends outlines again each time devicePixelRatio changes', async () => {
    const media = mockScaleMedia();
    const { container } = render(<NoteLayer />);

    await waitFor(() => {
      expect(layerReady).toHaveBeenCalledTimes(1);
    });
    const paper = container.querySelector('[data-layer-paper]');
    if (paper instanceof HTMLElement) stubRectFromStyle(paper);

    expect(setLayerPapers).toHaveBeenCalledTimes(1);
    expect(vi.mocked(setLayerPapers).mock.calls[0]?.[1]).toBe(1);

    Object.defineProperty(window, 'devicePixelRatio', {
      configurable: true,
      writable: true,
      value: 1.5,
    });
    media.triggerChange();

    await waitFor(() => {
      expect(setLayerPapers).toHaveBeenCalledTimes(2);
    });
    expect(setLayerPapers).toHaveBeenLastCalledWith(
      [
        [
          [32, 40],
          [268, 40],
          [268, 220],
          [32, 220],
        ],
      ],
      1.5,
    );

    Object.defineProperty(window, 'devicePixelRatio', {
      configurable: true,
      writable: true,
      value: 2,
    });
    media.triggerChange();

    await waitFor(() => {
      expect(setLayerPapers).toHaveBeenCalledTimes(3);
    });
    expect(setLayerPapers).toHaveBeenLastCalledWith(
      [
        [
          [32, 40],
          [268, 40],
          [268, 220],
          [32, 220],
        ],
      ],
      2,
    );
  });

  it('does not call layerReady while setLayerPapers is still pending', async () => {
    mockScaleMedia();
    let resolveSend: (() => void) | undefined;
    vi.mocked(setLayerPapers).mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          resolveSend = resolve;
        }),
    );

    render(<NoteLayer />);

    await waitFor(() => {
      expect(setLayerPapers).toHaveBeenCalledTimes(1);
    });
    await Promise.resolve();
    expect(layerReady).not.toHaveBeenCalled();

    resolveSend?.();
    await waitFor(() => {
      expect(layerReady).toHaveBeenCalledTimes(1);
    });
  });

  it('reports ready after 250 ms even when animation frames never run', async () => {
    vi.useFakeTimers();
    mockScaleMedia();
    vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 1);

    render(<NoteLayer />);
    await act(async () => {
      await Promise.resolve();
    });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(249);
    });
    expect(setLayerPapers).not.toHaveBeenCalled();
    expect(layerReady).not.toHaveBeenCalled();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(setLayerPapers).toHaveBeenCalledTimes(1);
    expect(layerReady).toHaveBeenCalledTimes(1);
  });

  it('reports failures to load or send papers', async () => {
    mockScaleMedia();
    vi.mocked(layerNotes).mockRejectedValueOnce(new Error('cannot load'));
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });

    cleanup();
    vi.mocked(layerFailed).mockClear();
    vi.mocked(layerNotes).mockResolvedValueOnce([SAMPLE_NOTE]);
    vi.mocked(setLayerPapers).mockRejectedValueOnce(new Error('cannot send'));
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });
  });

  it('reports the layer as failed when a note throws while rendering', async () => {
    mockScaleMedia();
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const brokenNote = { ...SAMPLE_NOTE };
    Object.defineProperty(brokenNote, 'color', {
      get() {
        throw new Error('render boom');
      },
    });
    vi.mocked(layerNotes).mockResolvedValueOnce([brokenNote]);
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });
  });

  it('calls pressLayer on pointerdown in capture phase even when a paper stops propagation', async () => {
    mockScaleMedia();
    const { container } = render(<NoteLayer />);

    await waitFor(() => {
      expect(layerReady).toHaveBeenCalledTimes(1);
    });

    const paper = container.querySelector('[data-layer-paper]');
    expect(paper).not.toBeNull();
    if (!paper) return;
    paper.addEventListener('pointerdown', (event) => {
      event.stopPropagation();
    });

    fireEvent.pointerDown(paper);
    expect(pressLayer).toHaveBeenCalledTimes(1);
  });
});
