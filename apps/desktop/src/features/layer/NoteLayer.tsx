import { Component, type ReactNode, useEffect, useRef, useState } from 'react';

import type { LayerNote as LayerNoteData } from '../../api/bindings';
import { layerFailed, layerNotes, layerReady, pressLayer, setLayerPapers } from '../../api/layers';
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

function NoteLayerContent() {
  const [notes, setNotes] = useState<LayerNoteData[] | null>(null);
  const stageRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let active = true;
    layerNotes().then(
      (loaded) => {
        if (active) setNotes(loaded);
      },
      () => {
        if (active) reportFailure();
      },
    );
    return () => {
      active = false;
    };
  }, []);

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
    if (notes === null) return;
    let active = true;
    let started = false;
    let firstFrame = 0;
    let secondFrame = 0;

    const sendPapers = createPaperSender(
      () => {
        const stage = stageRef.current;
        if (!stage) return Promise.resolve();
        return setLayerPapers(collectOutlines(stage), window.devicePixelRatio);
      },
      () => {
        if (active) reportFailure();
      },
    );

    const onResize = () => {
      void sendPapers();
    };
    const stopScale = watchScale(() => {
      void sendPapers();
    });
    window.addEventListener('resize', onResize);

    const startInitialSend = () => {
      if (!active || started) return;
      started = true;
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
    const fallbackTimer = setTimeout(startInitialSend, 250);
    firstFrame = window.requestAnimationFrame(() => {
      secondFrame = window.requestAnimationFrame(startInitialSend);
    });

    return () => {
      active = false;
      window.cancelAnimationFrame(firstFrame);
      window.cancelAnimationFrame(secondFrame);
      clearTimeout(fallbackTimer);
      window.removeEventListener('resize', onResize);
      stopScale();
    };
  }, [notes]);

  return (
    <div ref={stageRef} className="layer-stage">
      {notes?.map((note) => (
        <LayerNote key={note.id} note={note} />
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
