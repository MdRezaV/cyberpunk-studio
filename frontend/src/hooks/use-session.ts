/**
 * The session autosave.
 *
 * The studio writes what it is doing to disk, so the next launch finds
 * the picture, the effect settings and the view exactly as they were
 * left. The write is debounced, so dragging a slider does not fill the
 * disk with a session per frame.
 */

import { useEffect } from "react";
import * as ipc from "@/lib/ipc";
import { sessionFrom } from "@/lib/session";
import { useStudio } from "@/state/store";

/** The debounce window in milliseconds. */
export const SAVE_DEBOUNCE_MS = 250;

export function useSession(): void {
  const schema = useStudio((store) => store.schema);
  const image = useStudio((store) => store.image);
  const state = useStudio((store) => store.state);
  const view = useStudio((store) => store.view);
  const restored = useStudio((store) => store.sessionRestored);

  useEffect(() => {
    // Nothing is written before the session of the last run is in place,
    // or the studio would overwrite it with an empty one.
    if (!restored || !schema) return;

    const timer = setTimeout(() => {
      void ipc.setSession(
        sessionFrom(schema.version, image?.path ?? null, state, view),
      );
    }, SAVE_DEBOUNCE_MS);

    return () => clearTimeout(timer);
  }, [restored, schema, image?.path, state, view]);
}
