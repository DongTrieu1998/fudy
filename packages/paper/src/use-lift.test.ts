import { StrictMode, useLayoutEffect } from 'react';
import { act, cleanup, renderHook } from '@testing-library/react';
import { flushSync } from 'react-dom';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { useLift } from './use-lift';

interface FakeRafController {
  pendingCount: () => number;
  flush: (timestamp: number) => void;
}

interface FakeReducedMotionController {
  setReduced: (reduced: boolean) => void;
}

function installFakeRaf(): FakeRafController {
  let nextId = 1;
  const callbacks = new Map<number, FrameRequestCallback>();

  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback): number => {
    const id = nextId;
    nextId += 1;
    callbacks.set(id, cb);
    return id;
  });

  vi.stubGlobal('cancelAnimationFrame', (id: number): void => {
    callbacks.delete(id);
  });

  return {
    pendingCount: () => callbacks.size,
    flush: (timestamp: number) => {
      const batch = [...callbacks.entries()];
      callbacks.clear();
      for (const [, cb] of batch) {
        cb(timestamp);
      }
    },
  };
}

function installFakeReducedMotion(initial: boolean): FakeReducedMotionController {
  let matches = initial;
  const listeners = new Set<() => void>();

  const mediaQueryList = {
    get matches(): boolean {
      return matches;
    },
    media: '(prefers-reduced-motion: reduce)',
    addEventListener: (_type: string, listener: () => void): void => {
      listeners.add(listener);
    },
    removeEventListener: (_type: string, listener: () => void): void => {
      listeners.delete(listener);
    },
  };

  vi.stubGlobal('matchMedia', () => mediaQueryList);

  return {
    setReduced: (reduced: boolean) => {
      matches = reduced;
      // Like a browser, which lets React draw after each listener.
      for (const listener of [...listeners]) {
        flushSync(listener);
      }
    },
  };
}

let raf: FakeRafController;
let motion: FakeReducedMotionController;

beforeEach(() => {
  raf = installFakeRaf();
  motion = installFakeReducedMotion(false);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test('returns target on first render without scheduling animation frames', () => {
  const { result } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
    wrapper: StrictMode,
  });

  expect(result.current).toBe(1);
  expect(raf.pendingCount()).toBe(0);
});

test('F-NOTE-11/A2: reduced motion jumps in the same render and never schedules a frame', () => {
  motion.setReduced(true);

  const { result, rerender } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
    wrapper: StrictMode,
  });

  expect(result.current).toBe(1);
  expect(raf.pendingCount()).toBe(0);

  rerender({ target: 2.1 });
  expect(result.current).toBe(2.1);
  expect(raf.pendingCount()).toBe(0);
});

test('F-NOTE-11/A2: toggling reduced motion midway jumps and does not replay', () => {
  const { result, rerender } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
    wrapper: StrictMode,
  });

  rerender({ target: 2.1 });
  expect(raf.pendingCount()).toBe(1);

  act(() => {
    raf.flush(1000);
  });
  act(() => {
    raf.flush(1060);
  });
  expect(result.current).toBeGreaterThan(1);
  expect(result.current).toBeLessThan(2.1);

  act(() => {
    motion.setReduced(true);
  });
  expect(result.current).toBe(2.1);
  expect(raf.pendingCount()).toBe(0);

  act(() => {
    motion.setReduced(false);
  });
  expect(result.current).toBe(2.1);
  expect(raf.pendingCount()).toBe(0);
});

test('F-NOTE-11/A2: turning reduced motion off never draws a lift from before', () => {
  motion.setReduced(true);
  const drawn: number[] = [];
  const { rerender } = renderHook(
    ({ target }) => {
      const lift = useLift(target);
      useLayoutEffect(() => {
        drawn.push(lift);
      });
    },
    { initialProps: { target: 1.3 } },
  );
  rerender({ target: 1 });
  drawn.length = 0;

  act(() => {
    motion.setReduced(false);
  });

  expect(drawn.length).toBeGreaterThan(0);
  expect(new Set(drawn)).toEqual(new Set([1]));
  expect(raf.pendingCount()).toBe(0);
});

test('animates through intermediate values and finishes exactly on target in 180 ms', () => {
  const { result, rerender } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
    wrapper: StrictMode,
  });

  rerender({ target: 2.1 });
  expect(raf.pendingCount()).toBe(1);

  act(() => {
    raf.flush(1000);
  });
  expect(result.current).toBe(1);

  act(() => {
    raf.flush(1090);
  });
  expect(result.current).toBeGreaterThan(1);
  expect(result.current).toBeLessThan(2.1);
  expect(raf.pendingCount()).toBe(1);

  act(() => {
    raf.flush(1180);
  });
  expect(result.current).toBe(2.1);
  expect(raf.pendingCount()).toBe(0);
});

test('produces identical progress at 60 Hz and 144 Hz for the same elapsed time', () => {
  const steps60 = [0, 16.67, 33.33, 50, 66.67, 83.33, 90];
  const steps144 = [
    0, 6.94, 13.89, 20.83, 27.78, 34.72, 41.67, 48.61, 55.56, 62.5, 69.44, 76.39, 83.33, 90,
  ];

  const runAtTimestamps = (timestamps: number[]): number => {
    const { result, rerender, unmount } = renderHook(({ target }) => useLift(target), {
      initialProps: { target: 1 },
    });
    rerender({ target: 2.1 });
    for (const ts of timestamps) {
      act(() => {
        raf.flush(ts);
      });
    }
    const val = result.current;
    unmount();
    return val;
  };

  const at90At60Hz = runAtTimestamps(steps60);
  const at90At144Hz = runAtTimestamps(steps144);
  expect(at90At60Hz).toBeCloseTo(at90At144Hz, 6);

  const at180At60Hz = runAtTimestamps([...steps60, 180]);
  const at180At144Hz = runAtTimestamps([...steps144, 180]);
  expect(at180At60Hz).toBe(2.1);
  expect(at180At144Hz).toBe(2.1);
});

test('restarts smoothly from the currently drawn value when target changes midway', () => {
  const { result, rerender } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
  });

  rerender({ target: 2.1 });
  act(() => {
    raf.flush(0);
  });
  act(() => {
    raf.flush(90);
  });

  const midValue = result.current;
  expect(midValue).toBeGreaterThan(1);
  expect(midValue).toBeLessThan(2.1);

  rerender({ target: 1 });
  expect(result.current).toBe(midValue);

  act(() => {
    raf.flush(100);
  });
  expect(result.current).toBe(midValue);

  act(() => {
    raf.flush(190);
  });
  expect(result.current).toBeLessThan(midValue);
  expect(result.current).toBeGreaterThan(1);

  act(() => {
    raf.flush(280);
  });
  expect(result.current).toBe(1);
  expect(raf.pendingCount()).toBe(0);
});

test('cancels the scheduled animation frame on unmount', () => {
  const { rerender, unmount } = renderHook(({ target }) => useLift(target), {
    initialProps: { target: 1 },
  });

  rerender({ target: 2.1 });
  expect(raf.pendingCount()).toBe(1);

  unmount();
  expect(raf.pendingCount()).toBe(0);
});
