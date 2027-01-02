import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { windowLabel } from './api/window';
import { App } from './app';

vi.mock('./api/window');
vi.mock('./features/layer', () => ({
  NoteLayer: () => <div data-testid="note-layer" />,
}));
vi.mock('./features/about', () => ({
  AboutWindow: () => <div data-testid="about-window" />,
}));

afterEach(() => {
  cleanup();
  document.documentElement.classList.remove('layer-window', 'app-window');
  vi.restoreAllMocks();
});

describe('window page routing', () => {
  it('renders NoteLayer for layer-* window labels', () => {
    for (const label of ['layer-0-pinned', 'layer-1-normal']) {
      vi.mocked(windowLabel).mockReturnValue(label);
      render(<App />);
      expect(screen.getByTestId('note-layer')).toBeTruthy();
      expect(document.documentElement.classList.contains('layer-window')).toBe(true);
      expect(document.documentElement.classList.contains('app-window')).toBe(false);
      cleanup();
      document.documentElement.classList.remove('layer-window', 'app-window');
    }
  });

  it('renders AboutWindow for non-layer labels', () => {
    vi.mocked(windowLabel).mockReturnValue('about');
    render(<App />);
    expect(screen.getByTestId('about-window')).toBeTruthy();
    expect(document.documentElement.classList.contains('app-window')).toBe(true);
  });
});
