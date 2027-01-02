import { Component, type ReactNode, useCallback, useEffect, useRef, useState } from 'react';

import type { LayerContent } from '../../api/bindings';
import {
  focusLayer,
  layerFailed,
  layerNotes,
  layerReady,
  onLayerNotes,
  pressLayer,
  setLayerPapers,
} from '../../api/layers';
import { LayerNote } from './LayerNote';
import { collectOutlines } from './outline';
import { createPaperSender, watchScale } from './shape-sync';
import './layer.css';

function reportFailure(): void {
  void layerFailed().catch(() => undefined);
}

interface ErrorBoundaryState {
  failed: boolean;
}

class LayerErrorBoundary extends Component<{ children: ReactNode }, ErrorBoundaryState> {
  state: ErrorBoundaryState = { failed: false };

  static getDerivedStateFromError(): ErrorBoundaryState {
    return { failed: true };
  }

  componentDidCatch(): void {
    reportFailure();
  }

  render(): ReactNode {
    return this.state.failed ? null : this.props.children;
  }
}

/** The notes of this layer, loaded again each time Rust says that they changed. */
function useLayerContent(): LayerContent | null {
  const [content, setContent] = useState<LayerContent | null>(null);

  useEffect(() => {
    let active = true;
    let asked = 0;
    let shown = 0;
    let stop: (() => void) | undefined;

    const load = () => {
      const turn = ++asked;
      layerNotes().then(
        (loaded) => {
          // An older answer that arrives late must not replace a newer one.
          if (!active || turn < shown) return;
          shown = turn;
          setContent(loaded);
        },
        () => {
          if (active && turn > shown) reportFailure();
        },
      );
    };

    // Subscribed first, so that no change between the two is missed.
    onLayerNotes(load).then(
      (unlisten) => {
        if (!active) {
          unlisten();
          return;
        }
        stop = unlisten;
        load();
      },
      () => {
        if (active) reportFailure();
      },
    );

    return () => {
      active = false;
      stop?.();
    };
  }, []);

  return content;
}

function NoteLayerContent() {
  const content = useLayerContent();
  const stageRef = useRef<HTMLDivElement>(null);
  const senderRef = useRef<() => Promise<boolean>>(null);
  /** Set with the first send: before it, changes need no send of their own. */
  const startedRef = useRef(false);
  const focusedRef = useRef<string>(null);
  const loaded = content !== null;

  const sendPapers = useCallback(() => {
    // One sender for the life of the page, so that two sends never overlap.
    senderRef.current ??= createPaperSender(() => {
      const stage = stageRef.current;
      if (!stage) return Promise.resolve();
      return setLayerPapers(collectOutlines(stage), window.devicePixelRatio);
    }, reportFailure);
    return senderRef.current();
  }, []);

  const sendChange = useCallback(() => {
    if (startedRef.current) void sendPapers();
  }, [sendPapers]);

  useEffect(() => {
    const onPointerDown = () => {
      void pressLayer().catch(() => undefined);
    };
    window.addEventListener('pointerdown', onPointerDown, true);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown, true);
    };
  }, []);

  useEffect(() => {
    const stopScale = watchScale(sendChange);
    window.addEventListener('resize', sendChange);
    return () => {
      window.removeEventListener('resize', sendChange);
      stopScale();
    };
  }, [sendChange]);

  // Declared before the first send, which covers the first notes by itself.
  useEffect(() => {
    if (content === null) return;
    const { focus } = content;
    const box =
      focus !== null && focus !== focusedRef.current
        ? Array.from(stageRef.current?.querySelectorAll<HTMLElement>('[data-note-id]') ?? [])
            .find((note) => note.dataset['noteId'] === focus)
            ?.querySelector('textarea')
        : undefined;
    if (focus === null || !box) {
      sendChange();
      return;
    }
    // The user is waiting to type: no frame is waited for.
    focusedRef.current = focus;
    box.focus();
    box.setSelectionRange(box.value.length, box.value.length);
    void sendPapers().then((ok) => {
      // Rust logs why it could not give the keyboard.
      if (ok) void focusLayer(focus).catch(() => undefined);
    });
  }, [content, sendChange, sendPapers]);

  // The first send, after which the layer is ready, with or without notes.
  useEffect(() => {
    if (!loaded) return;
    let active = true;
    let started = false;
    let firstFrame = 0;
    let secondFrame = 0;

    const start = () => {
      if (!active || started) return;
      started = true;
      startedRef.current = true;
      window.cancelAnimationFrame(firstFrame);
      window.cancelAnimationFrame(secondFrame);
      clearTimeout(fallbackTimer);
      void sendPapers().then((ok) => {
        if (!active || !ok) return;
        void layerReady().catch(() => {
          if (active) reportFailure();
        });
      });
    };

    // Wait for the first paint, or fall back when frames are paused while covered or locked.
    const fallbackTimer = setTimeout(start, 250);
    firstFrame = window.requestAnimationFrame(() => {
      secondFrame = window.requestAnimationFrame(start);
    });

    return () => {
      active = false;
      window.cancelAnimationFrame(firstFrame);
      window.cancelAnimationFrame(secondFrame);
      clearTimeout(fallbackTimer);
    };
  }, [loaded, sendPapers]);

  return (
    <div ref={stageRef} className="layer-stage">
      {content?.notes.map((note) => (
        <LayerNote key={note.id} note={note} onOutlineChange={sendChange} />
      ))}
    </div>
  );
}

export function NoteLayer() {
  return (
    <LayerErrorBoundary>
      <NoteLayerContent />
    </LayerErrorBoundary>
  );
}
