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
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const dragging = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);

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
    (event.currentTarget as HTMLElement).releasePointerCapture(event.pointerId);
  }, []);

  const onWheel = useCallback(
    (event: React.WheelEvent) => {
      event.preventDefault();
      const factor = event.deltaY < 0 ? 1.1 : 1 / 1.1;
      const next = Math.min(8, Math.max(0.1, scale * factor));
      setView({ fit: false, zoom: next });
    },
    [scale, setView],
  );

  const setWipe = useCallback(
    (clientX: number) => {
      const rect = container.current?.getBoundingClientRect();
      if (!rect) return;
      const ratio = (clientX - rect.left) / rect.width;
      setView({ wipe: Math.min(1, Math.max(0, ratio)) });
    },
    [setView],
  );

  const onWipePointerDown = (event: React.PointerEvent) => {
    event.stopPropagation();
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    setWipe(event.clientX);
  };

  const onWipePointerMove = (event: React.PointerEvent) => {
    if (!dragging.current) return;
    setWipe(event.clientX);
  };

  if (!image) {
    return (
      <div className="cyber-grid flex h-full items-center justify-center">
        <div className="text-center">
          <p className="neon-text text-sm font-semibold tracking-[0.2em] text-chart-cyan uppercase">
            Cyberpunk Studio
          </p>
          <p className="mt-2 text-xs text-muted-foreground">
            Open an image to start — drag & drop it onto the canvas.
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
      className="cyber-grid relative h-full w-full overflow-hidden"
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
          <div className="relative">
            {view.mode !== "processed" ? (
              <img
                src={originalUrl ?? ""}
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
                className="pointer-events-none absolute inset-y-0 w-px bg-chart-cyan shadow-[0_0_10px_var(--chart-cyan)]"
                style={{ left: `${wipePercent}%` }}
              >
                <div
                  data-wipe-handle
                  onPointerDown={onWipePointerDown}
                  onPointerMove={onWipePointerMove}
                  onPointerUp={onPointerUp}
                  className="pointer-events-auto absolute top-1/2 left-1/2 h-8 w-8 -translate-x-1/2 -translate-y-1/2 cursor-ew-resize rounded-full border border-chart-cyan bg-background/80"
                />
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
          className="flex items-center justify-center bg-muted/40 text-[10px] text-muted-foreground"
          style={{ width, height }}
        >
          {label}
        </div>
      )}
      <figcaption className="pt-1 text-center text-[10px] tracking-wider text-muted-foreground uppercase">
        {label}
      </figcaption>
    </figure>
  );
}
