import { paperOutline } from '@fudy/paper';
import { act, cleanup, fireEvent, render, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { LayerContent, LayerNote as LayerNoteData, PlacedNote } from '../../api/bindings';
import {
  focusLayer,
  layerFailed,
  layerNotes,
  layerReady,
  onLayerNotes,
  pressLayer,
  setLayerPapers,
} from '../../api/layers';
import { editNote } from '../../api/notes';
import { LayerNote } from './LayerNote';
import { NoteLayer } from './NoteLayer';
import { collectOutlines } from './outline';
import { createPaperSender } from './shape-sync';

vi.mock('../../api/layers');
vi.mock('../../api/notes');

const SAMPLE_NOTE: LayerNoteData = {
  id: 'note-1',
  x: 32,
  y: 40,
  width: 236,
  height: { fixed: 180 },
  color: 'cream',
  pinned: true,
  title: '',
  body: 'rau',
};

const SECOND_NOTE: LayerNoteData = { ...SAMPLE_NOTE, id: 'note-2', x: 64, y: 72, body: '' };

function content(notes: LayerNoteData[], focus: string | null = null): LayerContent {
  return { notes, focus };
}

function outlineOf(note: LayerNoteData, height: number, lift = 1) {
  return paperOutline({ width: note.width, height }, lift).map(([x, y]) => [
    x + note.x,
    y + note.y,
  ]);
}

const observers = new Map<Element, () => void>();

class FakeResizeObserver {
  private readonly targets: Element[] = [];

  constructor(private readonly callback: ResizeObserverCallback) {}

  observe(target: Element): void {
    // The paper watches its own `svg`; only the notes matter here.
    if (!(target instanceof HTMLElement)) return;
    this.targets.push(target);
    observers.set(target, () => {
      this.callback([], this);
    });
  }

  unobserve(target: Element): void {
    observers.delete(target);
  }

  disconnect(): void {
    for (const target of this.targets) observers.delete(target);
  }
}

/** The height that jsdom, which has no layout, reports for notes of automatic height. */
let autoHeight = 128;

/** Places every element where its style says. */
function stubLayout() {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const style = this instanceof HTMLElement ? this.style : null;
    const left = Number.parseFloat(style?.left ?? '') || 0;
    const top = Number.parseFloat(style?.top ?? '') || 0;
    const width = Number.parseFloat(style?.width ?? '') || 0;
    const height = Number.parseFloat(style?.height ?? '') || autoHeight;
    return {
      x: left,
      y: top,
      left,
      top,
      right: left + width,
      bottom: top + height,
      width,
      height,
      toJSON: () => ({}),
    };
  });
}

/** Fake `matchMedia` that lets tests trigger a `devicePixelRatio` change event. */
function mockScaleMedia() {
  const listeners = new Set<EventListener>();
  vi.stubGlobal('matchMedia', (query: string) => {
    const isScale = query.startsWith('(resolution');
    return {
      // Reduced motion, so that a paper changes its lift at once.
      matches: true,
      media: query,
      addEventListener: (_type: string, listener: EventListener) => {
        if (isScale) listeners.add(listener);
      },
      removeEventListener: (_type: string, listener: EventListener) => {
        listeners.delete(listener);
      },
    };
  });
  return {
    triggerChange() {
      const current = Array.from(listeners);
      listeners.clear();
      for (const listener of current) {
        listener(new Event('change'));
      }
    },
  };
}

let media: ReturnType<typeof mockScaleMedia>;
/** What Rust's `layer:notes` event calls. */
let notesChanged: () => void;
const unlisten = vi.fn();

beforeEach(() => {
  observers.clear();
  autoHeight = 128;
  media = mockScaleMedia();
  vi.stubGlobal('ResizeObserver', FakeResizeObserver);
  stubLayout();
  vi.mocked(layerNotes).mockResolvedValue(content([SAMPLE_NOTE]));
  vi.mocked(onLayerNotes).mockImplementation((handler) => {
    notesChanged = handler;
    return Promise.resolve(unlisten);
  });
  vi.mocked(setLayerPapers).mockResolvedValue(undefined);
  vi.mocked(pressLayer).mockResolvedValue(undefined);
  vi.mocked(layerReady).mockResolvedValue(undefined);
  vi.mocked(layerFailed).mockResolvedValue(undefined);
  vi.mocked(focusLayer).mockResolvedValue(undefined);
  vi.mocked(editNote).mockResolvedValue({} as PlacedNote);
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
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});

async function ready() {
  const view = render(<NoteLayer />);
  await waitFor(() => {
    expect(layerReady).toHaveBeenCalledTimes(1);
  });
  return view;
}

async function settle(milliseconds = 0) {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
}

function boxes(container: HTMLElement): HTMLTextAreaElement[] {
  return Array.from(container.querySelectorAll('textarea'));
}

function box(container: HTMLElement, index = 0): HTMLTextAreaElement {
  const found = boxes(container)[index];
  if (!found) throw new Error('no text box');
  return found;
}

function lastPapers() {
  return vi.mocked(setLayerPapers).mock.calls.at(-1)?.[0];
}

describe('NoteLayer', () => {
  it('outlines follow the sheet and exclude the shadow', () => {
    const { container } = render(<LayerNote note={SAMPLE_NOTE} onOutlineChange={vi.fn()} />);
    const paper = container.querySelector('[data-layer-paper]');
    expect(paper).toBeInstanceOf(HTMLElement);
    if (!(paper instanceof HTMLElement)) return;
    expect(paper.style.left).toBe('32px');
    expect(paper.style.top).toBe('40px');
    expect(paper.style.width).toBe('236px');
    expect(paper.style.height).toBe('180px');

    const [outline] = collectOutlines(container);
    expect(outline).toEqual(outlineOf(SAMPLE_NOTE, 180));
    for (const [x, y] of outline ?? []) {
      expect(x).toBeGreaterThanOrEqual(32);
      expect(x).toBeLessThanOrEqual(268);
      expect(y).toBeGreaterThanOrEqual(40);
      expect(y).toBeLessThanOrEqual(220);
    }
  });

  it('leaves the height of an automatic note to its text', () => {
    const note: LayerNoteData = { ...SAMPLE_NOTE, height: 'auto' };
    const { container } = render(<LayerNote note={note} onOutlineChange={vi.fn()} />);
    const paper = container.querySelector<HTMLElement>('[data-layer-paper]');
    expect(paper?.style.height).toBe('');
    expect(paper?.dataset['height']).toBe('auto');
    expect(box(container).getAttribute('aria-label')).toBe('Nội dung note');
    expect(box(container).getAttribute('spellcheck')).toBe('false');
    expect(box(container).value).toBe('rau');
    expect(container.querySelector('svg.paper')?.getAttribute('data-color')).toBe('cream');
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
    await ready();
    expect(setLayerPapers).toHaveBeenCalledTimes(1);
    expect(vi.mocked(setLayerPapers).mock.calls[0]?.[1]).toBe(1);

    for (const [index, ratio] of [1.5, 2].entries()) {
      Object.defineProperty(window, 'devicePixelRatio', {
        configurable: true,
        writable: true,
        value: ratio,
      });
      media.triggerChange();

      await waitFor(() => {
        expect(setLayerPapers).toHaveBeenCalledTimes(index + 2);
      });
      expect(setLayerPapers).toHaveBeenLastCalledWith([outlineOf(SAMPLE_NOTE, 180)], ratio);
    }
  });

  it('sends outlines again when a note changes its size', async () => {
    const note: LayerNoteData = { ...SAMPLE_NOTE, height: 'auto' };
    vi.mocked(layerNotes).mockResolvedValue(content([note]));
    const { container } = await ready();
    expect(lastPapers()).toEqual([outlineOf(note, 128)]);

    autoHeight = 240;
    const paper = container.querySelector('[data-layer-paper]');
    await act(async () => {
      if (paper) observers.get(paper)?.();
      await Promise.resolve();
    });

    expect(lastPapers()).toEqual([outlineOf(note, 240)]);
  });

  it('lifts the paper and sends its outline while a mouse is over it', async () => {
    const { container } = await ready();
    const paper = container.querySelector<HTMLElement>('[data-layer-paper]');
    if (!paper) throw new Error('no note');
    const sends = () => vi.mocked(setLayerPapers).mock.calls.length;

    const before = sends();
    fireEvent.pointerEnter(paper, { pointerType: 'touch' });
    expect(paper.dataset['state']).toBe('rest');
    expect(sends()).toBe(before);

    await act(async () => {
      fireEvent.pointerEnter(paper, { pointerType: 'mouse' });
      await Promise.resolve();
    });
    expect(paper.dataset['state']).toBe('hover');
    expect(lastPapers()).toEqual([outlineOf(SAMPLE_NOTE, 180, 1.3)]);

    await act(async () => {
      fireEvent.pointerLeave(paper, { pointerType: 'mouse' });
      await Promise.resolve();
    });
    expect(lastPapers()).toEqual([outlineOf(SAMPLE_NOTE, 180)]);
  });

  it('reports ready with no notes at all', async () => {
    vi.mocked(layerNotes).mockResolvedValue(content([]));
    await ready();
    expect(setLayerPapers).toHaveBeenCalledWith([], 1);
    expect(focusLayer).not.toHaveBeenCalled();
  });

  it('subscribes before it loads, and stops listening when it goes away', async () => {
    const view = await ready();
    const [subscribed] = vi.mocked(onLayerNotes).mock.invocationCallOrder;
    const [loaded] = vi.mocked(layerNotes).mock.invocationCallOrder;
    expect(subscribed).toBeLessThan(loaded ?? 0);
    view.unmount();
    expect(unlisten).toHaveBeenCalledTimes(1);
  });

  it('loads again on the event and sends the new outlines', async () => {
    const { container } = await ready();
    vi.mocked(layerNotes).mockResolvedValue(content([SAMPLE_NOTE, SECOND_NOTE]));

    act(() => {
      notesChanged();
    });

    await waitFor(() => {
      expect(boxes(container)).toHaveLength(2);
      expect(lastPapers()).toEqual([outlineOf(SAMPLE_NOTE, 180), outlineOf(SECOND_NOTE, 180)]);
    });
    expect(layerReady).toHaveBeenCalledTimes(1);
  });

  it('never replaces a newer answer with an older one that arrives late', async () => {
    const { container } = await ready();
    let answerLate: ((value: LayerContent) => void) | undefined;
    vi.mocked(layerNotes)
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            answerLate = resolve;
          }),
      )
      .mockResolvedValue(content([SAMPLE_NOTE, SECOND_NOTE]));

    act(() => {
      notesChanged();
      notesChanged();
    });
    await waitFor(() => {
      expect(boxes(container)).toHaveLength(2);
    });

    await act(async () => {
      answerLate?.(content([SAMPLE_NOTE]));
      await Promise.resolve();
    });
    expect(boxes(container)).toHaveLength(2);
  });

  it('F-NOTE-01/A1: gives a new note the keyboard once, after its outline was sent', async () => {
    const { container } = await ready();
    vi.mocked(setLayerPapers).mockClear();
    vi.mocked(layerNotes).mockResolvedValue(
      content([SAMPLE_NOTE, { ...SECOND_NOTE, body: 'cá' }], 'note-2'),
    );

    act(() => {
      notesChanged();
    });

    await waitFor(() => {
      expect(focusLayer).toHaveBeenCalledWith('note-2');
    });
    const added = box(container, 1);
    expect(document.activeElement).toBe(added);
    expect(added.selectionStart).toBe(2);
    expect(added.selectionEnd).toBe(2);
    const [sent] = vi.mocked(setLayerPapers).mock.invocationCallOrder;
    const [focused] = vi.mocked(focusLayer).mock.invocationCallOrder;
    expect(sent).toBeLessThan(focused ?? 0);

    // The same wish again, before Rust has taken it: the user may have clicked elsewhere.
    box(container, 0).focus();
    await act(async () => {
      notesChanged();
      await Promise.resolve();
    });
    expect(focusLayer).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(box(container, 0));
  });

  it('focuses a note that was already wished for when the page loaded', async () => {
    vi.mocked(layerNotes).mockResolvedValue(content([SAMPLE_NOTE], 'note-1'));
    const { container } = await ready();
    expect(focusLayer).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(box(container));
  });

  it('saves the text after a pause in typing', async () => {
    vi.useFakeTimers();
    const { container } = render(<NoteLayer />);
    await settle();

    fireEvent.change(box(container), { target: { value: 'rau muống' } });
    await settle(499);
    fireEvent.change(box(container), { target: { value: 'rau muống, cá' } });
    await settle(499);
    expect(editNote).not.toHaveBeenCalled();

    await settle(1);
    expect(editNote).toHaveBeenCalledTimes(1);
    expect(editNote).toHaveBeenCalledWith('note-1', { body: 'rau muống, cá' }, null);

    fireEvent.blur(box(container));
    expect(editNote).toHaveBeenCalledTimes(1);
  });

  it('saves the text at once on blur', async () => {
    const { container } = await ready();
    fireEvent.change(box(container), { target: { value: 'thịt' } });
    fireEvent.blur(box(container));
    expect(editNote).toHaveBeenCalledWith('note-1', { body: 'thịt' }, null);
  });

  it('does not save while an input method is composing', async () => {
    vi.useFakeTimers();
    const { container } = render(<NoteLayer />);
    await settle();

    fireEvent.compositionStart(box(container));
    fireEvent.change(box(container), { target: { value: 'tie' } });
    fireEvent.blur(box(container));
    await settle(5000);
    expect(editNote).not.toHaveBeenCalled();

    fireEvent.change(box(container), { target: { value: 'tiế' } });
    fireEvent.compositionEnd(box(container));
    await settle(500);
    expect(editNote).toHaveBeenCalledTimes(1);
    expect(editNote).toHaveBeenCalledWith('note-1', { body: 'tiế' }, null);
  });

  it('keeps a failed save for the next chance', async () => {
    const { container } = await ready();
    vi.mocked(editNote).mockRejectedValueOnce(new Error('disk full'));
    await act(async () => {
      fireEvent.change(box(container), { target: { value: 'sữa' } });
      fireEvent.blur(box(container));
      await Promise.resolve();
    });

    fireEvent.blur(box(container));
    expect(editNote).toHaveBeenCalledTimes(2);
    expect(editNote).toHaveBeenLastCalledWith('note-1', { body: 'sữa' }, null);
  });

  it('saves unsaved text once on unmount within 500 ms, even while composing', async () => {
    vi.useFakeTimers();
    const { container, unmount } = render(<NoteLayer />);
    await settle();

    fireEvent.compositionStart(box(container));
    fireEvent.change(box(container), { target: { value: 'cà phê' } });
    await settle(200);
    expect(editNote).not.toHaveBeenCalled();

    unmount();
    expect(editNote).toHaveBeenCalledTimes(1);
    expect(editNote).toHaveBeenCalledWith('note-1', { body: 'cà phê' }, null);

    await settle(500);
    expect(editNote).toHaveBeenCalledTimes(1);
  });

  it('saves nothing on unmount when there is no unsaved text', async () => {
    const { unmount } = await ready();
    unmount();
    expect(editNote).not.toHaveBeenCalled();
  });

  it('still saves the newest text when an earlier pending save fails', async () => {
    vi.useFakeTimers();
    let rejectFirst: ((error: Error) => void) | undefined;
    vi.mocked(editNote).mockImplementationOnce(
      () =>
        new Promise<PlacedNote>((_resolve, reject) => {
          rejectFirst = reject;
        }),
    );

    const { container } = render(<NoteLayer />);
    await settle();

    fireEvent.change(box(container), { target: { value: 'cũ' } });
    fireEvent.blur(box(container));
    expect(editNote).toHaveBeenCalledTimes(1);
    expect(editNote).toHaveBeenLastCalledWith('note-1', { body: 'cũ' }, null);

    fireEvent.change(box(container), { target: { value: 'mới' } });
    await act(async () => {
      rejectFirst?.(new Error('disk full'));
      await Promise.resolve();
    });

    await settle(500);
    expect(editNote).toHaveBeenCalledTimes(2);
    expect(editNote).toHaveBeenLastCalledWith('note-1', { body: 'mới' }, null);
  });

  it('never replaces typed text when the notes are loaded again', async () => {
    const { container } = await ready();
    fireEvent.change(box(container), { target: { value: 'đang gõ' } });
    vi.mocked(layerNotes).mockResolvedValue(content([{ ...SAMPLE_NOTE, body: 'cũ' }, SECOND_NOTE]));

    act(() => {
      notesChanged();
    });

    await waitFor(() => {
      expect(boxes(container)).toHaveLength(2);
    });
    expect(box(container).value).toBe('đang gõ');
  });

  it('does not call layerReady while setLayerPapers is still pending', async () => {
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
    vi.spyOn(window, 'requestAnimationFrame').mockImplementation(() => 1);

    render(<NoteLayer />);
    await settle();

    await settle(249);
    expect(setLayerPapers).not.toHaveBeenCalled();
    expect(layerReady).not.toHaveBeenCalled();

    await settle(1);
    expect(setLayerPapers).toHaveBeenCalledTimes(1);
    expect(layerReady).toHaveBeenCalledTimes(1);
  });

  it('reports failures to load or send papers', async () => {
    vi.mocked(layerNotes).mockRejectedValueOnce(new Error('cannot load'));
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });

    cleanup();
    vi.mocked(layerFailed).mockClear();
    vi.mocked(setLayerPapers).mockRejectedValueOnce(new Error('cannot send'));
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });
  });

  it('reports the layer as failed when a note throws while rendering', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const brokenNote = { ...SAMPLE_NOTE };
    Object.defineProperty(brokenNote, 'color', {
      get() {
        throw new Error('render boom');
      },
    });
    vi.mocked(layerNotes).mockResolvedValueOnce(content([brokenNote]));
    render(<NoteLayer />);

    await waitFor(() => {
      expect(layerFailed).toHaveBeenCalledTimes(1);
    });
  });

  it('calls pressLayer on pointerdown in capture phase even when a paper stops propagation', async () => {
    const { container } = await ready();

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
