/**
 * The live preview: a debounced render of the current state.
 *
 * Slider spam is collapsed into a single render (120 ms debounce) and stale
 * results are dropped, so only the newest state is ever shown.
 */

import { useEffect, useRef } from "react";
import * as ipc from "@/lib/ipc";
import { stateSignature } from "@/lib/types";
import { useStudio } from "@/state/store";

/** The debounce window in milliseconds. */
export const DEBOUNCE_MS = 120;

export function usePreview(): void {
  const state = useStudio((store) => store.state);
  const imagePath = useStudio((store) => store.image?.path ?? null);
  const maxEdge = useStudio((store) => store.settings.preview_max_size);
  const setPreview = useStudio((store) => store.setPreview);
  const setRendering = useStudio((store) => store.setRendering);
  const setStatus = useStudio((store) => store.setStatus);

  const requestId = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const objectUrl = useRef<string | null>(null);

  const signature = stateSignature(state);

  useEffect(() => {
    if (!imagePath) return;

    const id = ++requestId.current;
    if (timer.current) clearTimeout(timer.current);

    timer.current = setTimeout(async () => {
      setRendering(true);
      try {
        const payload = await ipc.renderPreview(state, maxEdge);
        if (id !== requestId.current) return; // a newer request superseded this one
        const blob = new Blob([new Uint8Array(payload.png)], { type: "image/png" });
        const url = URL.createObjectURL(blob);
        if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
        objectUrl.current = url;
        setPreview(url, payload.width, payload.height, payload.duration_ms);
      } catch (error) {
        if (id === requestId.current) {
          setStatus(`Render failed: ${String(error)}`);
        }
      } finally {
        if (id === requestId.current) setRendering(false);
      }
    }, DEBOUNCE_MS);

    return () => {
      if (timer.current) clearTimeout(timer.current);
    };
    // `signature` captures every value of the state.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signature, imagePath, maxEdge]);

  useEffect(() => {
    return () => {
      if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
    };
  }, []);
}
