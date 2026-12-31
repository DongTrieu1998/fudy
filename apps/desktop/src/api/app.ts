import { getVersion } from '@tauri-apps/api/app';

/** The version in tauri.conf.json, the only place that holds it. */
export function appVersion(): Promise<string> {
  return getVersion();
}
