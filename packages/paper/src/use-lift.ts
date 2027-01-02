import { useEffect, useRef, useState, useSyncExternalStore } from 'react';

const DURATION_MS = 180;
const REDUCED_MOTION_QUERY = '(prefers-reduced-motion: reduce)';

function easeOut(progress: number): number {
  const inverse = 1 - progress;
  return 1 - inverse * inverse * inverse;
}

function subscribeReducedMotion(onStoreChange: () => void): () => void {
  const media = window.matchMedia(REDUCED_MOTION_QUERY);
  media.addEventListener('change', onStoreChange);
  return () => {
    media.removeEventListener('change', onStoreChange);
  };
}

function isReducedMotion(): boolean {
  return window.matchMedia(REDUCED_MOTION_QUERY).matches;
}

/** The lift to draw now, easing towards `target` whenever it changes. */
export function useLift(target: number): number {
  const reducedMotion = useSyncExternalStore(subscribeReducedMotion, isReducedMotion);
  const [lift, setLift] = useState(target);
  const currentRef = useRef(target);

  // While rendering, so that turning reduced motion off again never draws an older lift.
  if (reducedMotion && lift !== target) {
    setLift(target);
  }

  useEffect(() => {
    if (reducedMotion) {
      currentRef.current = target;
      return;
    }
    const from = currentRef.current;
    if (from === target) {
      return;
    }

    let startTime: number | null = null;
    let frameId = 0;

    const step = (now: number): void => {
      startTime ??= now;
      const progress = Math.min(1, Math.max(0, (now - startTime) / DURATION_MS));
      const next = progress >= 1 ? target : from + (target - from) * easeOut(progress);
      currentRef.current = next;
      setLift(next);
      if (progress < 1) {
        frameId = requestAnimationFrame(step);
      }
    };

    frameId = requestAnimationFrame(step);
    return () => {
      cancelAnimationFrame(frameId);
    };
  }, [target, reducedMotion]);

  return reducedMotion ? target : lift;
}
