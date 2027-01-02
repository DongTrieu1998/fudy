import './paper.css';

import { memo, useCallback, useId, useMemo, useState } from 'react';
import { flushSync } from 'react-dom';

import { GRAIN_TILE, creaseSeed, paperGeometry } from './geometry';
import type { PaperSize } from './geometry';
import grainUrl from './grain.png';
import { useLift } from './use-lift';

export type PaperColor = 'cream' | 'peach' | 'sage' | 'powder' | 'ivory';
export type PaperState = 'rest' | 'hover' | 'drag';

export interface PaperProps {
  noteId: string;
  color: PaperColor;
  state?: PaperState;
  restLift?: number;
}

const STATE_MULTIPLIER: Record<PaperState, number> = {
  rest: 1,
  hover: 1.3,
  drag: 2.1,
};

const EMPTY_SIZE: PaperSize = { width: 0, height: 0 };

/**
 * Draws the paper sheet and shadow behind its parent element.
 * The parent must be positioned (for example `position: relative` or `absolute`)
 * and set `isolation: isolate` so that `z-index: -1` keeps the paper behind this note's text but above
 * whatever is under the note.
 */
export const Paper = memo(function Paper({
  noteId,
  color,
  state = 'rest',
  restLift = 1,
}: PaperProps) {
  const id = useId();
  const [size, setSize] = useState<PaperSize>(EMPTY_SIZE);

  const handleSvgRef = useCallback((svg: SVGSVGElement | null): (() => void) | undefined => {
    if (!svg) {
      return;
    }
    const applySize = (width: number, height: number): void => {
      setSize((prev) =>
        prev.width === width && prev.height === height ? prev : { width, height },
      );
    };

    if (svg.clientWidth > 0 && svg.clientHeight > 0) {
      applySize(svg.clientWidth, svg.clientHeight);
    }

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) {
        return;
      }
      const { width, height } = entry.contentRect;
      // Without flushSync React may redraw a frame later, and the paper lags behind the note's edge.
      flushSync(() => {
        applySize(width, height);
      });
    });
    observer.observe(svg);

    return () => {
      observer.disconnect();
    };
  }, []);

  const lift = useLift(restLift * STATE_MULTIPLIER[state]);
  const seed = useMemo(() => creaseSeed(noteId), [noteId]);
  const hasSize = size.width > 0 && size.height > 0;
  const geometry = useMemo(
    () => (hasSize ? paperGeometry(size, lift, seed) : null),
    [hasSize, size, lift, seed],
  );

  const shadowGradId = `${id}-pps`;
  const curlGradId = `${id}-ppc`;
  const topGradId = `${id}-ppt`;
  const creaseLightGradId = `${id}-ppk`;
  const creaseShadeGradId = `${id}-ppj`;
  const clipId = `${id}-clip`;
  const contactFilterId = `${id}-b1`;
  const castFilterId = `${id}-b2`;
  const creaseFilterId = `${id}-b3`;
  const grainId = `${id}-grain`;

  return (
    <svg
      ref={handleSvgRef}
      className="paper"
      data-color={color}
      aria-hidden="true"
      focusable="false"
    >
      {geometry !== null && (
        <>
          <defs>
            {/* sRGB: in the default linear space a dark shadow rounds to visible purple bands. */}
            <filter
              id={contactFilterId}
              filterUnits="userSpaceOnUse"
              colorInterpolationFilters="sRGB"
              x={-8}
              y={-8}
              width={size.width + 16}
              height={size.height + 20}
            >
              <feGaussianBlur stdDeviation="1.3" />
            </filter>
            <filter
              id={castFilterId}
              filterUnits="userSpaceOnUse"
              colorInterpolationFilters="sRGB"
              x={-28}
              y={-28}
              width={size.width + 1.5 * geometry.effectiveLift + 56}
              height={size.height + 9 * geometry.effectiveLift + 56}
            >
              <feGaussianBlur stdDeviation="7" />
            </filter>
            <filter
              id={creaseFilterId}
              filterUnits="userSpaceOnUse"
              colorInterpolationFilters="sRGB"
              x={-8}
              y={-8}
              width={size.width + 16}
              height={size.height + 16}
            >
              <feGaussianBlur stdDeviation="0.7" />
            </filter>
            <pattern
              id={grainId}
              width={GRAIN_TILE}
              height={GRAIN_TILE}
              patternUnits="userSpaceOnUse"
            >
              <image href={grainUrl} width={GRAIN_TILE} height={GRAIN_TILE} />
            </pattern>
            <linearGradient id={shadowGradId} x1="0" x2="1" y1="0.2" y2="1">
              <stop offset="0.1" className="paper-shadow-near" />
              <stop offset="0.6" className="paper-shadow-mid" />
              <stop offset="1" className="paper-shadow-far" />
            </linearGradient>
            <linearGradient
              id={curlGradId}
              gradientUnits="userSpaceOnUse"
              x1={geometry.curl.x1}
              y1={geometry.curl.y1}
              x2={geometry.curl.x2}
              y2={geometry.curl.y2}
            >
              <stop className="paper-curl-shade-clear" />
              <stop
                offset="0.42"
                className="paper-curl-shade"
                stopOpacity={geometry.curl.shadeOpacity}
              />
              <stop offset="0.68" className="paper-curl-light-clear" />
              <stop offset="1" className="paper-curl-light" />
            </linearGradient>
            <linearGradient id={topGradId} x2="0" y2="1">
              <stop className="paper-top-light" />
              <stop offset="0.5" className="paper-top-mid" />
              <stop offset="1" className="paper-top-shade" />
            </linearGradient>
            <linearGradient id={creaseLightGradId}>
              <stop className="paper-crease-light-clear" />
              <stop offset="0.5" className="paper-crease-light-peak" />
              <stop offset="1" className="paper-crease-light-clear" />
            </linearGradient>
            <linearGradient id={creaseShadeGradId}>
              <stop className="paper-crease-shade-clear" />
              <stop offset="0.5" className="paper-crease-shade-peak" />
              <stop offset="1" className="paper-crease-shade-clear" />
            </linearGradient>
            <clipPath id={clipId}>
              <path d={geometry.sheet} />
            </clipPath>
          </defs>
          <path
            filter={`url(#${castFilterId})`}
            fill={`url(#${shadowGradId})`}
            d={geometry.castShadow}
          />
          <path
            className="paper-contact"
            filter={`url(#${contactFilterId})`}
            d={geometry.contactShadow}
          />
          <path className="paper-sheet" d={geometry.sheet} />
          <g clipPath={`url(#${clipId})`}>
            <rect width={size.width} height={size.height} fill={`url(#${topGradId})`} />
            <g className="paper-crease" filter={`url(#${creaseFilterId})`}>
              <path
                className="paper-crease-shade"
                stroke={`url(#${creaseShadeGradId})`}
                d={geometry.creaseShade}
              />
              <path
                className="paper-crease-light"
                stroke={`url(#${creaseLightGradId})`}
                d={geometry.creaseLight}
              />
            </g>
            <rect width={size.width} height={size.height} fill={`url(#${curlGradId})`} />
            <rect
              className="paper-grain"
              width={size.width}
              height={size.height}
              fill={`url(#${grainId})`}
            />
          </g>
          <path className="paper-edge" d={geometry.sheet} />
        </>
      )}
    </svg>
  );
});
