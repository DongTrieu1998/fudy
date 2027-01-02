import { describe, expect, test } from 'vitest';

import { MAX_CURL_SHADE } from './geometry';
import paperCss from './paper.css?raw';
import tokensCss from './tokens.css?raw';

type Rgb = [number, number, number];

const GRAIN_COST = 0.02;

const PAPER_TOKENS = [
  '--paper-cream',
  '--paper-peach',
  '--paper-sage',
  '--paper-powder',
  '--paper-ivory',
] as const;

function parseCustomProperties(cssBlock: string): Map<string, string> {
  const map = new Map<string, string>();
  for (const match of cssBlock.matchAll(/(--[a-z0-9-]+)\s*:\s*([^;]+);/gi)) {
    const name = match[1];
    const value = match[2];
    if (name && value) {
      map.set(name.trim(), value.trim());
    }
  }
  return map;
}

function splitLightAndDark(css: string): { light: Map<string, string>; dark: Map<string, string> } {
  const darkRegex = /@media\s*\(\s*prefers-color-scheme\s*:\s*dark\s*\)\s*\{([\s\S]*?)\}\s*\}/g;
  const darkBlocks: string[] = [];
  const lightOnly = css.replace(darkRegex, (fullMatch) => {
    darkBlocks.push(fullMatch);
    return '';
  });
  return {
    light: parseCustomProperties(lightOnly),
    dark: parseCustomProperties(darkBlocks.join('\n')),
  };
}

function parseHex(hex: string): Rgb {
  const clean = hex.replace('#', '');
  const full =
    clean.length === 3
      ? clean
          .split('')
          .map((ch) => ch + ch)
          .join('')
      : clean;
  if (!/^[0-9a-f]{6}$/i.test(full)) {
    throw new Error(`Invalid hex color: ${hex}`);
  }
  return [
    Number.parseInt(full.slice(0, 2), 16) / 255,
    Number.parseInt(full.slice(2, 4), 16) / 255,
    Number.parseInt(full.slice(4, 6), 16) / 255,
  ];
}

function toLinear(channel: number): number {
  return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
}

function relativeLuminance(rgb: Rgb): number {
  return 0.2126 * toLinear(rgb[0]) + 0.7152 * toLinear(rgb[1]) + 0.0722 * toLinear(rgb[2]);
}

function contrastFromLuminance(l1: number, l2: number): number {
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

// Browsers blend in sRGB, not in linear light, and the difference decides this test.
function blend(under: Rgb, over: Rgb, alpha: number): Rgb {
  const mix = (i: 0 | 1 | 2): number => under[i] * (1 - alpha) + over[i] * alpha;
  return [mix(0), mix(1), mix(2)];
}

function getRequired(map: Map<string, string>, key: string): string {
  const value = map.get(key);
  if (value === undefined) {
    throw new Error(`Missing CSS token: ${key}`);
  }
  return value;
}

describe('tokens.css', () => {
  test('F-NOTE-05/A3: ink and muted text meet WCAG AA 4.5:1 on all five papers', () => {
    const { light } = splitLightAndDark(tokensCss);

    const inkLum = relativeLuminance(parseHex(getRequired(light, '--paper-ink')));
    const mutedLum = relativeLuminance(parseHex(getRequired(light, '--paper-muted')));
    const shade = parseHex(getRequired(light, '--paper-shade'));
    const bottomShade = Number(
      /\.paper-top-shade\s*{[^}]*stop-opacity:\s*([\d.]+)/.exec(paperCss)?.[1],
    );
    expect(bottomShade).toBeGreaterThan(0);

    for (const token of PAPER_TOKENS) {
      const paper = parseHex(getRequired(light, token));
      const paperLum = relativeLuminance(paper);

      expect(contrastFromLuminance(paperLum, inkLum)).toBeGreaterThanOrEqual(4.5);
      expect(contrastFromLuminance(paperLum, mutedLum)).toBeGreaterThanOrEqual(4.5);

      // Where the fold crosses the shading of the bottom edge. The grain darkens
      // the paper a little on average, which costs about 0.01 of contrast.
      const darkestLum = relativeLuminance(
        blend(blend(paper, shade, bottomShade), shade, MAX_CURL_SHADE),
      );

      expect(contrastFromLuminance(darkestLum, inkLum)).toBeGreaterThanOrEqual(4.5 + GRAIN_COST);
      expect(contrastFromLuminance(darkestLum, mutedLum)).toBeGreaterThanOrEqual(4.5 + GRAIN_COST);
    }
  });

  test('F-NOTE-05/A3: dark media query does not redefine paper colors or ink', () => {
    const { dark } = splitLightAndDark(tokensCss);

    expect(dark.size).toBeGreaterThan(0);
    for (const unchanged of [
      ...PAPER_TOKENS,
      '--paper-ink',
      '--paper-muted',
      '--paper-light',
      '--paper-shade',
    ]) {
      expect(dark.has(unchanged)).toBe(false);
    }
    expect(dark.has('--paper-shadow')).toBe(true);
    expect(dark.has('--paper-shadow-mid')).toBe(true);
    expect(dark.has('--paper-shadow-far')).toBe(true);
  });
});
