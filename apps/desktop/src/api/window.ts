import { getCurrentWindow } from '@tauri-apps/api/window';

/** The label of the current Tauri window. */
export function windowLabel(): string {
  return getCurrentWindow().label;
}
