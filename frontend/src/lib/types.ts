/**
 * The types of the engine schema, mirroring the Rust structures.
 */

export type ParamKind = "int" | "float" | "bool" | "enum" | "hex" | "colors";

export type ParamValue = number | boolean | string | null;

export interface ParamSpec {
  key: string;
  label: string;
  kind: ParamKind;
  group: string;
  minimum: number | null;
  maximum: number | null;
  step: number | null;
  decimals: number;
  unit: string;
  default: ParamValue;
  neutral: ParamValue;
  choices: string[];
  description: string;
  advanced: boolean;
  engine_target: string;
  placeholder: string;
}

export interface EffectGroup {
  id: string;
  title: string;
  description: string;
  icon: string;
  params: ParamSpec[];
  default_enabled: boolean;
  accent: string;
}

export interface Schema {
  version: string;
  groups: EffectGroup[];
}

export interface StudioState {
  values: Record<string, ParamValue>;
  enabled: Record<string, boolean>;
}

export interface ImageInfo {
  path: string;
  name: string;
  width: number;
  height: number;
}

export interface PreviewPayload {
  png: number[];
  width: number;
  height: number;
  duration_ms: number;
}

export interface PresetInfo {
  name: string;
  builtin: boolean;
  modified: boolean;
}

export interface Settings {
  preview_max_size: number;
  export_quality: number;
  preserve_exif: boolean;
  last_export_dir: string | null;
  theme: string;
  recent_files: string[];
}

export type ViewMode = "wipe" | "side_by_side" | "processed" | "original";

/** The view of the studio: the comparison mode, the zoom and the divider. */
export interface ViewState {
  mode: ViewMode;
  /** 0 = fit to the window, otherwise an absolute zoom factor. */
  zoom: number;
  fit: boolean;
  /** The position of the wipe divider, 0 - 1. */
  wipe: number;
  /** The focus mode hides both side panels. */
  focus: boolean;
}

/** The session: what the studio was doing when it was closed. */
export interface SessionDocument {
  /** The version of the parameter schema the values belong to. */
  schema: string;
  /** The path of the open picture. */
  image: string | null;
  /** The value of every parameter. */
  values: Record<string, ParamValue>;
  /** Whether every effect group is enabled. */
  enabled: Record<string, boolean>;
  /** The comparison mode, the zoom and the divider. */
  view: ViewState;
}

export type PreviewQuality = "fast" | "balanced" | "accurate";

/** The longest edge of the preview, per quality preset. */
export const PREVIEW_SIZES: Record<PreviewQuality, number> = {
  fast: 768,
  balanced: 1152,
  accurate: 1600,
};

/** The default state, used before the schema arrives. */
export function emptyState(): StudioState {
  return { values: {}, enabled: {} };
}

/** A deep, order independent copy of a state. */
export function cloneState(state: StudioState): StudioState {
  return {
    values: { ...state.values },
    enabled: { ...state.enabled },
  };
}

/** A stable signature of a state, used for change detection. */
export function stateSignature(state: StudioState): string {
  const values = Object.keys(state.values)
    .sort()
    .map((key) => `${key}=${String(state.values[key])}`)
    .join(",");
  const enabled = Object.keys(state.enabled)
    .sort()
    .map((key) => `${key}=${state.enabled[key] ? 1 : 0}`)
    .join(",");
  return `${values}|${enabled}`;
}

/** Build the initial state from the schema. */
export function stateFromSchema(schema: Schema): StudioState {
  const values: Record<string, ParamValue> = {};
  const enabled: Record<string, boolean> = {};
  for (const group of schema.groups) {
    enabled[group.id] = group.default_enabled;
    for (const param of group.params) {
      values[param.key] = param.default;
    }
  }
  return { values, enabled };
}
