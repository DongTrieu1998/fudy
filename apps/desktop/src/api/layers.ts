import { invoke } from '@tauri-apps/api/core';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

import type { LayerContent } from './bindings';

export type Point = readonly [number, number];
export type PaperOutline = readonly Point[];

export function layerNotes(): Promise<LayerContent> {
  return invoke<LayerContent>('layer_notes');
}

/** Rust says that the notes of this window changed. Events of other layers are not heard. */
export function onLayerNotes(handler: () => void): Promise<UnlistenFn> {
  return getCurrentWebviewWindow().listen('layer:notes', () => {
    handler();
  });
}

/** Asks for the keyboard for a note that Rust wished it for. */
export function focusLayer(id: string): Promise<void> {
  return invoke('focus_layer', { id });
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
