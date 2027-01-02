import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';

import {
  focusLayer,
  layerFailed,
  layerNotes,
  layerReady,
  onLayerNotes,
  pressLayer,
  setLayerPapers,
} from './layers';

afterEach(() => {
  clearMocks();
});

describe('the layer commands', () => {
  it('names the commands and arguments as Rust does', async () => {
    const calls: [string, unknown][] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      if (command === 'layer_notes') return { notes: [], focus: null };
      return undefined;
    });

    await layerNotes();
    await setLayerPapers(
      [
        [
          [10, 20],
          [246, 20],
          [246, 200],
          [10, 200],
        ],
      ],
      1.5,
    );
    await pressLayer();
    await layerReady();
    await layerFailed();
    await focusLayer('note-1');

    expect(calls).toEqual([
      ['layer_notes', {}],
      [
        'set_layer_papers',
        {
          papers: [
            [
              [10, 20],
              [246, 20],
              [246, 200],
              [10, 200],
            ],
          ],
          ratio: 1.5,
        },
      ],
      ['press_layer', {}],
      ['layer_ready', {}],
      ['layer_failed', {}],
      ['focus_layer', { id: 'note-1' }],
    ]);
  });

  it('listens for the reload of its own window only', async () => {
    const calls: [string, unknown][] = [];
    mockWindows('layer-0-pinned');
    mockIPC((command, args) => {
      calls.push([command, args]);
      return 1;
    });

    await onLayerNotes(() => undefined);

    expect(calls).toEqual([
      [
        'plugin:event|listen',
        expect.objectContaining({
          event: 'layer:notes',
          target: { kind: 'WebviewWindow', label: 'layer-0-pinned' },
        }),
      ],
    ]);
  });
});
