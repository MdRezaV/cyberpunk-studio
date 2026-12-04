/**
 * The canvas: the image with the comparison modes, zoom and pan.
 */

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useStudio } from "@/state/store";

export function Canvas() {
  const image = useStudio((store) => store.image);
  const originalUrl = useStudio((store) => store.originalUrl);
  const previewUrl = useStudio((store) => store.previewUrl);
  const view = useStudio((store) => store.view);
  const setView = useStudio((store) => store.setView);

  const container = useRef<HTMLDivElement | null>(null);
  const stage = useRef<HTMLDivElement | null>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const dragging = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const wiping = useRef(false);

  useLayoutEffect(() => {
    const element = container.current;
    if (!element) return;
    const observer = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (rect) setSize({ width: rect.width, height: rect.height });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const source = previewUrl ?? originalUrl;
  const width = image?.width ?? 0;
  const height = image?.height ?? 0;

  const fitScale =
    width > 0 && height > 0 && size.width > 0
      ? Math.min(size.width / width, size.height / height) * 0.94
      : 1;
  const scale = view.fit ? fitScale : view.zoom;

  // A new image resets the pan.
  useEffect(() => {
    setPan({ x: 0, y: 0 });
  }, [image?.path]);

  // Fitting the picture to the window recenters it.
  useEffect(() => {
    if (view.fit) setPan({ x: 0, y: 0 });
  }, [view.fit]);

  const onPointerDown = useCallback(
    (event: React.PointerEvent) => {
      if (event.button !== 0 && event.button !== 1) return;
      if ((event.target as HTMLElement).closest("[data-wipe-handle]")) return;
      dragging.current = {
        x: event.clientX,
        y: event.clientY,
        panX: pan.x,
        panY: pan.y,
      };
      (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    },
    [pan.x, pan.y],
  );

  const onPointerMove = useCallback((event: React.PointerEvent) => {
    const state = dragging.current;
    if (!state) return;
    setPan({
      x: state.panX + (event.clientX - state.x),
      y: state.panY + (event.clientY - state.y),
    });
  }, []);

  const onPointerUp = useCallback((event: React.PointerEvent) => {
    dragging.current = null;
    const element = event.currentTarget as HTMLElement;
    if (element.hasPointerCapture(event.pointerId)) {
      element.releasePointerCapture(event.pointerId);
    }
  }, []);

  /**
   * The wheel zooms around the pointer: the point under the cursor stays
   * under the cursor, so the detail you are looking at is the detail you
   * get closer to.
   */
  const onWheel = useCallback(
    (event: React.WheelEvent) => {
      event.preventDefault();
      const element = container.current;
      if (!element) return;

      const factor = event.deltaY < 0 ? 1.1 : 1 / 1.1;
      const next = Math.min(8, Math.max(0.1, scale * factor));
      if (next === scale) return;

      const rect = element.getBoundingClientRect();
      const centreX = rect.left + rect.width / 2;
      const centreY = rect.top + rect.height / 2;
      const ratio = next / scale;

      // The pointer, measured from the middle of the picture.
      const offsetX = event.clientX - (centreX + pan.x);
      const offsetY = event.clientY - (centreY + pan.y);

      setPan({
        x: event.clientX - centreX - offsetX * ratio,
        y: event.clientY - centreY - offsetY * ratio,
      });
      setView({ fit: false, zoom: next });
    },
    [scale, pan.x, pan.y, setView],
  );

  /**
   * The divider is measured against the picture, not against the canvas:
   * the picture is scaled and centred, so the canvas would put the divider
   * somewhere else entirely.
   */
  const wipeRatio = useCallback(
    (clientX: number) => {
      const stageRect = stage.current?.getBoundingClientRect();
      const rect =
        stageRect && stageRect.width > 0
          ? stageRect
          : container.current?.getBoundingClientRect();
      if (!rect || rect.width === 0) return null;
      return Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    },
    [],
  );

  const setWipe = useCallback(
    (clientX: number) => {
      const ratio = wipeRatio(clientX);
      if (ratio === null) return;
      setView({ wipe: ratio });
    },
    [setView, wipeRatio],
  );

  const onWipePointerDown = (event: React.PointerEvent) => {
    event.stopPropagation();
    event.preventDefault();
    wiping.current = true;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    setWipe(event.clientX);
  };

  const onWipePointerMove = (event: React.PointerEvent) => {
    if (!wiping.current) return;
    setWipe(event.clientX);
  };

  const onWipePointerUp = (event: React.PointerEvent) => {
    wiping.current = false;
    const element = event.currentTarget as HTMLElement;
    if (element.hasPointerCapture(event.pointerId)) {
      element.releasePointerCapture(event.pointerId);
    }
  };

  // The divider moves with the arrow keys, one percent or ten with shift.
  const onWipeKeyDown = (event: React.KeyboardEvent) => {
    const step = event.shiftKey ? 0.1 : 0.01;
    if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      event.preventDefault();
      setView({ wipe: Math.max(0, view.wipe - step) });
    } else if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      event.preventDefault();
      setView({ wipe: Math.min(1, view.wipe + step) });
    } else if (event.key === "Home") {
      event.preventDefault();
      setView({ wipe: 0 });
    } else if (event.key === "End") {
      event.preventDefault();
      setView({ wipe: 1 });
    }
  };

  if (!image) {
    return (
      <div className="flex h-full items-center justify-center">
        <div className="max-w-sm text-center">
          <p className="text-sm font-medium">No image open</p>
          <p className="mt-1 text-xs text-muted-foreground">
            Open a photo or drop one here to start grading.
          </p>
        </div>
      </div>
    );
  }

  const stageStyle: React.CSSProperties = {
    transform: `translate(${pan.x}px, ${pan.y}px) scale(${scale})`,
    transformOrigin: "center center",
  };

  const wipePercent = view.wipe * 100;

  return (
    <div
      ref={container}
      className="relative h-full w-full overflow-hidden bg-background"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onWheel={onWheel}
      data-testid="canvas"
    >
      <div
        className="absolute inset-0 flex items-center justify-center"
        style={stageStyle}
      >
        {view.mode === "side_by_side" ? (
          <div className="flex items-center justify-center gap-4">
            <ImageFrame url={originalUrl} width={width} height={height} label="Original" />
            <ImageFrame url={source} width={width} height={height} label="Processed" />
          </div>
        ) : (
          <div className="relative" ref={stage}>
            {view.mode !== "processed" && originalUrl ? (
              <img
                src={originalUrl}
                alt="Original"
                draggable={false}
                className="block max-w-none select-none"
                style={{ width, height }}
              />
            ) : null}
            {view.mode !== "original" && source ? (
              <img
                src={source}
                alt="Processed"
                draggable={false}
                className="absolute inset-0 block max-w-none select-none"
                style={{
                  width,
                  height,
                  clipPath:
                    view.mode === "wipe" ? `inset(0 0 0 ${wipePercent}%)` : undefined,
                }}
              />
            ) : null}

            {view.mode === "wipe" ? (
              <div
                className="pointer-events-none absolute inset-y-0 z-10"
                style={{ left: `${wipePercent}%` }}
              >
                <div className="absolute inset-y-0 -left-px w-px bg-primary" />

                {/* The grab area is a strip around the line, so the divider
                    can be caught anywhere along it. */}
                <div
                  data-wipe-handle
                  role="slider"
                  tabIndex={0}
                  aria-label="Comparison divider"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={Math.round(wipePercent)}
                  aria-valuetext={`${Math.round(wipePercent)}% processed`}
                  onPointerDown={onWipePointerDown}
                  onPointerMove={onWipePointerMove}
                  onPointerUp={onWipePointerUp}
                  onPointerCancel={onWipePointerUp}
                  onKeyDown={onWipeKeyDown}
                  className="pointer-events-auto absolute inset-y-0 -left-2 w-4 cursor-ew-resize touch-none outline-none"
                >
                  <span className="pointer-events-none absolute top-1/2 left-1/2 size-8 -translate-x-1/2 -translate-y-1/2 rounded-full border border-primary bg-background transition-transform focus-visible:ring-2 focus-visible:ring-ring" />
                </div>
              </div>
            ) : null}
          </div>
        )}
      </div>
    </div>
  );
}

function ImageFrame({
  url,
  width,
  height,
  label,
}: {
  url: string | null;
  width: number;
  height: number;
  label: string;
}) {
  return (
    <figure className="m-0">
      {url ? (
        <img
          src={url}
          alt={label}
          draggable={false}
          className="block max-w-none select-none"
          style={{ width, height }}
        />
      ) : (
        <div
          className="flex items-center justify-center bg-muted/40 text-xs text-muted-foreground"
          style={{ width, height }}
        >
          {label}
        </div>
      )}
      <figcaption className="pt-2 text-center text-xs text-muted-foreground">
        {label}
      </figcaption>
    </figure>
  );
}
