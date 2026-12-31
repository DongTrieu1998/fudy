import vi from '../../locales/vi.json';

export type MessageKey = keyof typeof vi;

/** The text for a key, with each `{name}` replaced by its value. */
export function t(key: MessageKey, values: Record<string, string> = {}): string {
  return vi[key].replace(/\{(\w+)\}/g, (placeholder, name: string) => values[name] ?? placeholder);
}
