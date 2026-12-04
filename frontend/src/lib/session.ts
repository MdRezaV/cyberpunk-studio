/**
 * The session: the state of the studio that survives a restart.
 *
 * The session holds the open picture, the value of every parameter, which
 * effect groups are enabled and the view of the canvas. It is written
 * whenever something changes and read back when the studio starts.
 */

import {
  stateFromSchema,
  type ParamValue,
  type Schema,
  type SessionDocument,
  type StudioState,
  type ViewMode,
  type ViewState,
} from "./types";

/** The comparison modes the studio knows. */
export const VIEW_MODES: ViewMode[] = ["wipe", "side_by_side", "processed", "original"];

/** The bounds of the zoom, the same ones the canvas uses. */
const MIN_ZOOM = 0.1;
const MAX_ZOOM = 8;

/** The view of a studio that was never used. */
export function defaultView(): ViewState {
  return { mode: "wipe", zoom: 1, fit: true, wipe: 0.5, focus: false };
}

/** The session of the studio as it is right now. */
export function sessionFrom(
  schema: string,
  image: string | null,
  state: StudioState,
  view: ViewState,
): SessionDocument {
  return {
    schema,
    image,
    values: { ...state.values },
    enabled: { ...state.enabled },
    view: { ...view },
  };
}

/**
 * Merge a saved session into the schema.
 *
 * Parameters the schema does not know are dropped, and parameters the
 * session does not have keep their default, so a session written by an
 * older version of the studio still opens.
 */
export function stateFromSession(schema: Schema, session: SessionDocument): StudioState {
  const state = stateFromSchema(schema);

  for (const [key, value] of Object.entries(session.values ?? {})) {
    if (!(key in state.values)) continue;
    state.values[key] = value as ParamValue;
  }

  for (const [group, enabled] of Object.entries(session.enabled ?? {})) {
    if (!(group in state.enabled)) continue;
    state.enabled[group] = Boolean(enabled);
  }

  return state;
}

/** The view of a saved session, checked against what the studio knows. */
export function viewFromSession(session: SessionDocument): ViewState {
  const view = session.view ?? defaultView();
  return {
    mode: VIEW_MODES.includes(view.mode) ? view.mode : "wipe",
    zoom: clamp(view.zoom, MIN_ZOOM, MAX_ZOOM),
    fit: Boolean(view.fit),
    wipe: clamp(view.wipe, 0, 1),
    focus: Boolean(view.focus),
  };
}

/** Keep a number inside a range, and away from values that are not numbers. */
function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, value));
}
