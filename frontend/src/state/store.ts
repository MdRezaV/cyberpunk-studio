/**
 * The central store of the studio.
 *
 * Everything the user can change lives here: the parameter state (with its
 * undo/redo history), the open image, the preview and the view settings.
 */

import { create } from "zustand";
import {
  cloneState,
  emptyState,
  stateFromSchema,
  type ImageInfo,
  type PresetInfo,
  type PreviewQuality,
  type Schema,
  type SessionDocument,
  type Settings,
  type StudioState,
  type ViewState,
} from "@/lib/types";
import { stateFromSession, viewFromSession } from "@/lib/session";
import * as ipc from "@/lib/ipc";

/** Two edits of the same control within this window share one undo step. */
const COALESCE_MS = 600;

interface StudioStore {
  schema: Schema | null;
  state: StudioState;
  past: StudioState[];
  future: StudioState[];
  /** The last edited control, used to coalesce undo steps. */
  lastEdit: { key: string; time: number } | null;

  image: ImageInfo | null;
  originalUrl: string | null;
  previewUrl: string | null;
  previewWidth: number;
  previewHeight: number;
  previewDuration: number;
  rendering: boolean;

  view: ViewState;
  settings: Settings;
  presets: PresetInfo[];
  status: string;

  /** The session of the last run, read at startup. */
  session: SessionDocument | null;
  /** Whether the session has been read back and put in place. */
  sessionRestored: boolean;

  init: () => Promise<void>;
  applySession: (session: SessionDocument) => void;
  setValue: (key: string, value: StudioState["values"][string]) => void;
  setGroupEnabled: (group: string, enabled: boolean) => void;
  resetGroup: (group: string) => void;
  resetAll: () => void;
  applyPreset: (name: string) => Promise<void>;
  refreshPresets: () => Promise<void>;
  undo: () => void;
  redo: () => void;
  setView: (patch: Partial<ViewState>) => void;
  setStatus: (status: string) => void;
  setImage: (image: ImageInfo | null, originalUrl: string | null) => void;
  setPreview: (url: string | null, width: number, height: number, duration: number) => void;
  setRendering: (rendering: boolean) => void;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  replaceSettings: (settings: Settings) => void;
}

const defaultSettings: Settings = {
  preview_max_size: 1024,
  export_quality: 95,
  preserve_exif: false,
  last_export_dir: null,
  theme: "dark",
  recent_files: [],
};

const defaultView: ViewState = {
  mode: "wipe",
  zoom: 1,
  fit: true,
  wipe: 0.5,
  focus: false,
};

/** The running initialisation, so a second mount reuses it. */
let initialisation: Promise<void> | null = null;

export const useStudio = create<StudioStore>((set, get) => ({
  schema: null,
  state: emptyState(),
  past: [],
  future: [],
  lastEdit: null,

  image: null,
  originalUrl: null,
  previewUrl: null,
  previewWidth: 0,
  previewHeight: 0,
  previewDuration: 0,
  rendering: false,

  view: { ...defaultView },
  settings: { ...defaultSettings },
  presets: [],
  status: "Ready",
  session: null,
  sessionRestored: false,

  init: async () => {
    // React's strict mode mounts the app twice; the second run must not start
    // a second round of requests.
    if (get().schema) return;
    if (!initialisation) {
      initialisation = (async () => {
        const [schema, settings, presets, session] = await Promise.all([
          ipc.getSchema(),
          ipc.getSettings(),
          ipc.listPresets(),
          ipc.getSession(),
        ]);
        set({
          schema,
          state: stateFromSchema(schema),
          settings: { ...defaultSettings, ...settings },
          presets,
          session,
          status: "Ready",
          // A studio without a session has nothing to restore.
          sessionRestored: session === null,
        });
      })().finally(() => {
        initialisation = null;
      });
    }
    await initialisation;
  },

  applySession: (session) => {
    const { schema } = get();
    if (!schema) return;
    set({
      state: stateFromSession(schema, session),
      view: viewFromSession(session),
      session,
      sessionRestored: true,
    });
  },

  setValue: (key, value) => {
    const { state, past, lastEdit } = get();
    if (state.values[key] === value) return;

    const now = Date.now();
    const coalesce =
      lastEdit !== null && lastEdit.key === key && now - lastEdit.time < COALESCE_MS;

    set({
      state: { ...state, values: { ...state.values, [key]: value } },
      past: coalesce ? past : [...past, cloneState(state)].slice(-100),
      future: [],
      lastEdit: { key, time: now },
    });
  },

  setGroupEnabled: (group, enabled) => {
    const { state, past } = get();
    if (state.enabled[group] === enabled) return;
    set({
      state: { ...state, enabled: { ...state.enabled, [group]: enabled } },
      past: [...past, cloneState(state)].slice(-100),
      future: [],
      lastEdit: null,
    });
  },

  resetGroup: (group) => {
    const { schema, state, past } = get();
    const definition = schema?.groups.find((entry) => entry.id === group);
    if (!definition) return;

    const values = { ...state.values };
    for (const param of definition.params) {
      values[param.key] = param.default;
    }
    set({
      state: { ...state, values },
      past: [...past, cloneState(state)].slice(-100),
      future: [],
      lastEdit: null,
    });
  },

  resetAll: () => {
    const { schema, state, past } = get();
    if (!schema) return;
    set({
      state: stateFromSchema(schema),
      past: [...past, cloneState(state)].slice(-100),
      future: [],
      lastEdit: null,
    });
  },

  applyPreset: async (name) => {
    const { past, state } = get();
    const presetState = await ipc.loadPreset(name);
    set({
      state: presetState,
      past: [...past, cloneState(state)].slice(-100),
      future: [],
      lastEdit: null,
      status: `Preset applied: ${name}`,
    });
  },

  refreshPresets: async () => {
    set({ presets: await ipc.listPresets() });
  },

  undo: () => {
    const { past, state, future } = get();
    if (past.length === 0) return;
    const previous = past[past.length - 1];
    set({
      state: previous,
      past: past.slice(0, -1),
      future: [cloneState(state), ...future].slice(0, 100),
      lastEdit: null,
    });
  },

  redo: () => {
    const { past, state, future } = get();
    if (future.length === 0) return;
    const next = future[0];
    set({
      state: next,
      past: [...past, cloneState(state)].slice(-100),
      future: future.slice(1),
      lastEdit: null,
    });
  },

  setView: (patch) => set({ view: { ...get().view, ...patch } }),

  setStatus: (status) => set({ status }),

  setImage: (image, originalUrl) => set({ image, originalUrl }),

  setPreview: (url, width, height, duration) =>
    set({ previewUrl: url, previewWidth: width, previewHeight: height, previewDuration: duration }),

  setRendering: (rendering) => set({ rendering }),

  updateSettings: async (patch) => {
    const settings = { ...get().settings, ...patch };
    set({ settings });
    await ipc.setSettings(settings);
  },

  replaceSettings: (settings) => set({ settings: { ...defaultSettings, ...settings } }),
}));

/** The preview quality presets offered in the toolbar. */
export const previewQualities: PreviewQuality[] = ["fast", "balanced", "accurate"];
