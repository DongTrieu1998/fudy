export interface PaperSize {
  width: number;
  height: number;
}

export type PaperState = 'rest' | 'hover' | 'drag';

/** How far the corner of a paper lifts in each state, as a multiple of the lift at rest. */
export const STATE_LIFT: Readonly<Record<PaperState, number>> = {
  rest: 1,
  hover: 1.3,
  drag: 2.1,
};

export interface CreaseSeed {
  s: number;
  t: number;
}

export interface CurlGradient {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  shadeOpacity: number;
}

export interface PaperGeometry {
  sheet: string;
  castShadow: string;
  contactShadow: string;
  creaseLight: string;
  creaseShade: string;
  curl: CurlGradient;
  /** The lift after short papers reduce it. */
  effectiveLift: number;
}

type Point = [number, number];

interface SheetControlPoints {
  topLeft: Point;
  topRight: Point;
  rightMid: Point;
  rightCurveC1: Point;
  rightCurveC2: Point;
  curlCorner: Point;
  bottomCurveC1: Point;
  bottomCurveC2: Point;
  bottomMid: Point;
  bottomLeft: Point;
}

const CURL_HEIGHT_CAP = 130;
/**
 * Does not deepen past the resting lift: a darker fold takes `--paper-muted` below 4.5:1 on peach
 * and powder (F-NOTE-05/A3).
 */
export const MAX_CURL_SHADE = 0.07;

/** CSS pixels. The image is twice that, drawn by the prototype's seeded generator. */
export const GRAIN_TILE = 420;
const BEZIER_STEPS = 16;

function fmt(value: number): string {
  return value.toFixed(2);
}

function effectiveLift(height: number, lift: number): number {
  return lift * Math.min(1, height / CURL_HEIGHT_CAP);
}

function sheetControlPoints(width: number, height: number, lift: number): SheetControlPoints {
  const l = effectiveLift(height, lift);
  const up = 9 * l;
  return {
    topLeft: [0.4, 0.3],
    topRight: [width, 0],
    rightMid: [width, height * 0.4],
    rightCurveC1: [width, height * 0.72],
    rightCurveC2: [width - 0.6 * l, height - up * 2.4],
    curlCorner: [width - 3.4 * l, height - up],
    bottomCurveC1: [width * 0.87, height - up * 0.32],
    bottomCurveC2: [width * 0.74, height],
    bottomMid: [width * 0.5, height],
    bottomLeft: [0.6, height - 0.5],
  };
}

function cubicBezier(p0: Point, c1: Point, c2: Point, p3: Point, t: number): Point {
  const u = 1 - t;
  const u2 = u * u;
  const t2 = t * t;
  const a = u2 * u;
  const b = 3 * u2 * t;
  const c = 3 * u * t2;
  const d = t2 * t;
  return [
    a * p0[0] + b * c1[0] + c * c2[0] + d * p3[0],
    a * p0[1] + b * c1[1] + c * c2[1] + d * p3[1],
  ];
}

export function creaseSeed(noteId: string): CreaseSeed {
  // FNV-1a with a Murmur3 avalanche finalizer so UUIDv7 strings sharing a timestamp prefix diverge.
  let hash = 0x811c9dc5;
  for (let i = 0; i < noteId.length; i += 1) {
    hash ^= noteId.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  hash ^= hash >>> 16;
  hash = Math.imul(hash, 0x85ebca6b);
  hash ^= hash >>> 13;
  hash = Math.imul(hash, 0xc2b2ae35);
  hash ^= hash >>> 16;

  const unsigned = hash >>> 0;
  return {
    s: (unsigned & 0xffff) / 0x10000,
    t: (unsigned >>> 16) / 0x10000,
  };
}

export function paperGeometry(size: PaperSize, lift: number, seed: CreaseSeed): PaperGeometry {
  const { width: w, height: h } = size;
  const l = effectiveLift(h, lift);
  const up = 9 * l;
  const cp = sheetControlPoints(w, h, lift);

  const sheet =
    `M${fmt(cp.topLeft[0])} ${fmt(cp.topLeft[1])}` +
    `L${fmt(cp.topRight[0])} ${fmt(cp.topRight[1])}` +
    `L${fmt(cp.rightMid[0])} ${fmt(cp.rightMid[1])}` +
    `C${fmt(cp.rightCurveC1[0])} ${fmt(cp.rightCurveC1[1])} ` +
    `${fmt(cp.rightCurveC2[0])} ${fmt(cp.rightCurveC2[1])} ` +
    `${fmt(cp.curlCorner[0])} ${fmt(cp.curlCorner[1])}` +
    `C${fmt(cp.bottomCurveC1[0])} ${fmt(cp.bottomCurveC1[1])} ` +
    `${fmt(cp.bottomCurveC2[0])} ${fmt(cp.bottomCurveC2[1])} ` +
    `${fmt(cp.bottomMid[0])} ${fmt(cp.bottomMid[1])}` +
    `L${fmt(cp.bottomLeft[0])} ${fmt(cp.bottomLeft[1])}Z`;

  const castShadow =
    `M7.00 ${fmt(h * 0.35)}` +
    `L${fmt(w - 6)} ${fmt(h * 0.3)}` +
    `L${fmt(w + 1.5 * l)} ${fmt(h + 5 * l)}` +
    `C${fmt(w * 0.82)} ${fmt(h + 9 * l)} ` +
    `${fmt(w * 0.5)} ${fmt(h + 3 * l)} ` +
    `6.00 ${fmt(h - 1)}Z`;

  const contactShadow =
    `M1.50 6.00` +
    `L${fmt(w - 1)} 6.00` +
    `L${fmt(w - 0.5)} ${fmt(h * 0.75)}` +
    `L${fmt(w - 1.5 * l)} ${fmt(h - up * 0.25)}` +
    `C${fmt(w * 0.8)} ${fmt(h + 2.4)} ` +
    `${fmt(w * 0.5)} ${fmt(h + 1.8)} ` +
    `1.50 ${fmt(h + 1)}Z`;

  const cx = w * (0.1 + 0.25 * seed.s);
  const cy = h * (0.55 + 0.2 * seed.t);
  const qx = w * 0.2;
  const qy = -h * 0.05 - 6;
  const dx = w * (0.42 + 0.2 * seed.t);
  const dy = h * (0.12 - 0.3 * seed.s);
  const creaseCurve = `q${fmt(qx)} ${fmt(qy)} ${fmt(dx)} ${fmt(dy)}`;
  const creaseShade = `M${fmt(cx)} ${fmt(cy + 1.2)}${creaseCurve}`;
  const creaseLight = `M${fmt(cx)} ${fmt(cy)}${creaseCurve}`;

  const radius = Math.min(110, h * 0.62, w * 0.5);

  return {
    effectiveLift: l,
    sheet,
    castShadow,
    contactShadow,
    creaseLight,
    creaseShade,
    curl: {
      x1: Number(fmt(w - radius)),
      y1: Number(fmt(h - radius)),
      x2: Number(fmt(w)),
      y2: Number(fmt(h)),
      shadeOpacity: MAX_CURL_SHADE * Math.min(l, 1),
    },
  };
}

export function paperOutline(size: PaperSize, lift: number): [number, number][] {
  if (!(size.width > 0 && size.height > 0)) {
    return [];
  }
  const cp = sheetControlPoints(size.width, size.height, lift);
  const points: [number, number][] = [cp.topLeft, cp.topRight, cp.rightMid];

  for (let i = 1; i <= BEZIER_STEPS; i += 1) {
    points.push(
      cubicBezier(cp.rightMid, cp.rightCurveC1, cp.rightCurveC2, cp.curlCorner, i / BEZIER_STEPS),
    );
  }
  for (let i = 1; i <= BEZIER_STEPS; i += 1) {
    points.push(
      cubicBezier(
        cp.curlCorner,
        cp.bottomCurveC1,
        cp.bottomCurveC2,
        cp.bottomMid,
        i / BEZIER_STEPS,
      ),
    );
  }

  points.push(cp.bottomLeft);
  return points;
}
