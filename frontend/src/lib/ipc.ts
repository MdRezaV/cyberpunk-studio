/**
 * The typed IPC bridge to the Rust backend.
 */

import { invoke } from "@tauri-apps/api/core";
import type {
  ImageInfo,
  PresetInfo,
  PreviewPayload,
  Schema,
  SessionDocument,
  Settings,
  StudioState,
} from "./types";

export const getSchema = () => invoke<Schema>("get_schema");

export const openImage = (path: string) => invoke<ImageInfo>("open_image", { path });

export const closeImage = () => invoke<void>("close_image");

export const renderPreview = (state: StudioState, maxEdge: number) =>
  invoke<PreviewPayload>("render_preview", { studioState: state, maxEdge });

export const renderPresetThumbnail = (name: string, size: number) =>
  invoke<number[]>("render_preset_thumbnail", { name, size });

export const exportImage = (
  state: StudioState,
  path: string,
  quality: number,
  preserveExif: boolean,
) =>
  invoke<{ path: string; bytes: number }>("export_image", {
    studioState: state,
    path,
    quality,
    preserveExif,
  });

export const listPresets = () => invoke<PresetInfo[]>("list_presets");

export const loadPreset = (name: string) => invoke<StudioState>("load_preset", { name });

export const savePreset = (name: string, state: StudioState) =>
  invoke<void>("save_preset", { name, studioState: state });

export const renamePreset = (oldName: string, newName: string) =>
  invoke<void>("rename_preset", { oldName, newName });

export const deletePreset = (name: string) => invoke<void>("delete_preset", { name });

export const getSettings = () => invoke<Settings>("get_settings");

export const setSettings = (settings: Settings) => invoke<void>("set_settings", { settings });

export const pushRecent = (path: string) => invoke<string[]>("push_recent", { path });

export const getSession = () => invoke<SessionDocument>("get_session");

export const setSession = (session: SessionDocument) =>
  invoke<void>("set_session", { session });

export const configDir = () => invoke<string>("config_dir");
