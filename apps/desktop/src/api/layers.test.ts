import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it } from 'vitest';

import { layerFailed, layerNotes, layerReady, pressLayer, setLayerPapers } from './layers';

afterEach(() => {
  clearMocks();
});

describe('the layer commands', () => {
  it('names the commands and arguments as Rust does', async () => {
    const calls: [string, unknown][] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      if (command === 'layer_notes') return [];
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
    ]);
  });
});
