import React, { useCallback, useEffect, useState } from 'react';

export const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

/** Width persisted per window, clamped to the layout's own range. */
export function useStoredWidth(key: string, fallback: number, min: number, max: number) {
  const [width, setWidth] = useState(() => {
    if (typeof window === 'undefined') return fallback;
    const stored = Number(window.localStorage.getItem(key));
    return Number.isFinite(stored) && stored > 0 ? clamp(stored, min, max) : fallback;
  });

  useEffect(() => {
    window.localStorage.setItem(key, String(width));
  }, [key, width]);

  return [width, setWidth] as const;
}

interface DragOptions {
  /** Called with the pointer delta while the drag runs. */
  onMove: (deltaX: number) => void;
  onEnd?: () => void;
}

/** Vertical splitter: pointer capture, col-resize cursor, no listeners left behind. */
export function useResizeDrag({ onMove, onEnd }: DragOptions) {
  const [dragging, setDragging] = useState(false);

  const start = useCallback(
    (event: React.PointerEvent) => {
      event.preventDefault();
      setDragging(true);
      const startX = event.clientX;
      let last = startX;
      document.body.style.cursor = 'col-resize';

      const move = (moveEvent: PointerEvent) => {
        onMove(moveEvent.clientX - last);
        last = moveEvent.clientX;
      };
      const up = () => {
        setDragging(false);
        document.body.style.cursor = '';
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
        onEnd?.();
      };

      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    },
    [onMove, onEnd],
  );

  return { dragging, start };
}
