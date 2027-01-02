import { describe, expect, test } from 'vitest';

import grainDataUrl from './grain.png?inline';
import { GRAIN_TILE, MAX_CURL_SHADE, creaseSeed, paperGeometry, paperOutline } from './geometry';

function signedArea(points: [number, number][]): number {
  let sum = 0;
  for (let i = 0; i < points.length; i += 1) {
    const a = points[i];
    const b = points[(i + 1) % points.length];
    if (a && b) {
      sum += a[0] * b[1] - b[0] * a[1];
    }
  }
  return sum / 2;
}

function curlCornerFromOutline(width: number, height: number, lift: number): [number, number] {
  const outline = paperOutline({ width, height }, lift);
  // Indices 0..2 are topLeft, topRight, rightMid; 16 steps of the first Bezier land at index 18.
  const corner = outline[18];
  if (!corner) {
    throw new Error('Expected curl corner point in outline');
  }
  return corner;
}

test('F-NOTE-11/A1: the grain has at least two image pixels for each CSS pixel', () => {
  const header = atob(grainDataUrl.slice(grainDataUrl.indexOf(',') + 1)).slice(16, 24);
  const readUint32 = (at: number): number =>
    [0, 1, 2, 3].reduce((value, i) => value * 256 + header.charCodeAt(at + i), 0);

  expect(readUint32(0)).toBeGreaterThanOrEqual(2 * GRAIN_TILE);
  expect(readUint32(4)).toBeGreaterThanOrEqual(2 * GRAIN_TILE);
});

describe('creaseSeed', () => {
  test('produces the same crease for the same note id', () => {
    const id = '019425a8-7c10-7000-8000-000000000001';
    expect(creaseSeed(id)).toEqual(creaseSeed(id));
  });

  test('produces different creases for UUIDv7 ids sharing a long prefix', () => {
    const a = creaseSeed('019425a8-7c10-7000-8000-000000000001');
    const b = creaseSeed('019425a8-7c10-7000-8000-000000000002');
    const c = creaseSeed('019425a8-7c10-7000-8000-000000000003');

    for (const seed of [a, b, c]) {
      expect(seed.s).toBeGreaterThanOrEqual(0);
      expect(seed.s).toBeLessThan(1);
      expect(seed.t).toBeGreaterThanOrEqual(0);
      expect(seed.t).toBeLessThan(1);
    }
    expect(a).not.toEqual(b);
    expect(b).not.toEqual(c);
    expect(a).not.toEqual(c);
  });
});

describe('paperGeometry and paperOutline', () => {
  test('keeps top edge flat and corners square', () => {
    const geom = paperGeometry({ width: 236, height: 200 }, 1, creaseSeed('flat-top'));
    expect(geom.sheet.startsWith('M0.40 0.30L236.00 0.00L236.00 80.00C')).toBe(true);
    expect(geom.sheet.endsWith('L0.60 199.50Z')).toBe(true);
  });

  test('lifts bottom-right corner by about 9 px at lift 1 for height >= 130 and less below', () => {
    const tall = curlCornerFromOutline(236, 200, 1);
    const cap = curlCornerFromOutline(236, 130, 1);
    const short = curlCornerFromOutline(236, 65, 1);
    const collapsed = curlCornerFromOutline(236, 42, 1);

    expect(200 - tall[1]).toBeCloseTo(9, 2);
    expect(130 - cap[1]).toBeCloseTo(9, 2);
    expect(65 - short[1]).toBeCloseTo(4.5, 2);
    expect(42 - collapsed[1]).toBeLessThan(4.5);
    expect(42 - collapsed[1]).toBeGreaterThan(2);
  });

  test('raises the bottom-right corner higher as lift increases', () => {
    const card = curlCornerFromOutline(236, 200, 0.6);
    const rest = curlCornerFromOutline(236, 200, 1);
    const hover = curlCornerFromOutline(236, 200, 1.3);
    const drag = curlCornerFromOutline(236, 200, 2.1);

    expect(card[1]).toBeGreaterThan(rest[1]);
    expect(rest[1]).toBeGreaterThan(hover[1]);
    expect(hover[1]).toBeGreaterThan(drag[1]);
  });

  test('outline stays in box, matches path endpoints, is clockwise, and is empty at size 0', () => {
    const size = { width: 236.5, height: 151.25 };
    const outline = paperOutline(size, 1.3);
    const geom = paperGeometry(size, 1.3, creaseSeed('outline-check'));

    expect(outline).toHaveLength(36);
    for (const [x, y] of outline) {
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(size.width);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(size.height);
    }

    // Screen coordinates (+x right, +y down): positive signed area means clockwise.
    expect(signedArea(outline)).toBeGreaterThan(0);

    const first = outline[0];
    const last = outline[outline.length - 1];
    const curl = outline[18];
    const bottomMid = outline[34];
    expect(first).toBeDefined();
    expect(last).toBeDefined();
    expect(curl).toBeDefined();
    expect(bottomMid).toBeDefined();
    if (first && last && curl && bottomMid) {
      expect(geom.sheet).toContain(`M${first[0].toFixed(2)} ${first[1].toFixed(2)}`);
      expect(geom.sheet).toContain(`${curl[0].toFixed(2)} ${curl[1].toFixed(2)}C`);
      expect(geom.sheet).toContain(`${bottomMid[0].toFixed(2)} ${bottomMid[1].toFixed(2)}L`);
      expect(geom.sheet).toContain(`L${last[0].toFixed(2)} ${last[1].toFixed(2)}Z`);
    }

    expect(paperOutline({ width: 0, height: 200 }, 1)).toEqual([]);
    expect(paperOutline({ width: 200, height: 0 }, 1)).toEqual([]);
    expect(paperOutline({ width: -10, height: 100 }, 1)).toEqual([]);
  });

  test('F-NOTE-11/A1: produces no NaN or Infinity from 1x1 up to 5000x5000', () => {
    const sizes = [
      { width: 1, height: 1 },
      { width: 120, height: 42 },
      { width: 236.5, height: 151.25 },
      { width: 1200, height: 1000 },
      { width: 5000, height: 5000 },
    ];
    const lifts = [0, 0.6, 1, 1.3, 2.1];
    const seed = creaseSeed('019425a8-7c10-7000-8000-000000000099');

    for (const size of sizes) {
      for (const lift of lifts) {
        const geom = paperGeometry(size, lift, seed);
        for (const path of [
          geom.sheet,
          geom.castShadow,
          geom.contactShadow,
          geom.creaseLight,
          geom.creaseShade,
        ]) {
          expect(path).not.toContain('NaN');
          expect(path).not.toContain('Infinity');
        }
        expect(Number.isFinite(geom.curl.x1)).toBe(true);
        expect(Number.isFinite(geom.curl.y1)).toBe(true);
        expect(Number.isFinite(geom.curl.x2)).toBe(true);
        expect(Number.isFinite(geom.curl.y2)).toBe(true);
        expect(Number.isFinite(geom.curl.shadeOpacity)).toBe(true);

        const outline = paperOutline(size, lift);
        expect(outline.length).toBeGreaterThan(0);
        for (const [x, y] of outline) {
          expect(Number.isFinite(x)).toBe(true);
          expect(Number.isFinite(y)).toBe(true);
        }
      }
    }
  });

  test('F-NOTE-05/A3: curl shade grows smoothly with the lift and stops at the resting one', () => {
    const seed = creaseSeed('smooth-opacity');
    const a = paperGeometry({ width: 236, height: 200 }, 0.6, seed);
    const b = paperGeometry({ width: 236, height: 200 }, 1, seed);
    const capped = paperGeometry({ width: 236, height: 200 }, 2.1, seed);

    expect(a.curl.shadeOpacity).toBeCloseTo(0.6 * MAX_CURL_SHADE, 6);
    expect(b.curl.shadeOpacity).toBeCloseTo(MAX_CURL_SHADE, 6);
    expect(capped.curl.shadeOpacity).toBeCloseTo(MAX_CURL_SHADE, 6);
  });
});
