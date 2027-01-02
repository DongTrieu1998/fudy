import { invoke } from '@tauri-apps/api/core';

import type { LayerNote } from './bindings';

export type Point = readonly [number, number];
export type PaperOutline = readonly Point[];

export function layerNotes(): Promise<LayerNote[]> {
  return invoke<LayerNote[]>('layer_notes');
}

export function setLayerPapers(papers: readonly PaperOutline[], ratio: number): Promise<void> {
  return invoke('set_layer_papers', { papers, ratio });
}

export function pressLayer(): Promise<void> {
  return invoke('press_layer');
}

export function layerReady(): Promise<void> {
  return invoke('layer_ready');
}

export function layerFailed(): Promise<void> {
  return invoke('layer_failed');
}
