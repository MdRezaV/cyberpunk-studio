/**
 * The IPC contract.
 *
 * The Rust side names its arguments in camelCase; these tests pin the exact
 * command names and argument keys the frontend sends, so a rename on either
 * side fails here instead of at runtime.
 */

import { describe, expect, it, vi } from "vitest";

const invoke = vi.fn().mockResolvedValue(undefined);

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invoke(...args),
}));

import * as ipc from "@/lib/ipc";

const COMMANDS: { name: string; keys: string[] }[] = [
  { name: "get_schema", keys: [] },
  { name: "open_image", keys: ["path"] },
  { name: "close_image", keys: [] },
  { name: "render_preview", keys: ["studioState", "maxEdge"] },
  { name: "render_preset_thumbnail", keys: ["name", "size"] },
  {
    name: "export_image",
    keys: ["studioState", "path", "quality", "preserveExif"],
  },
  { name: "list_presets", keys: [] },
  { name: "load_preset", keys: ["name"] },
  { name: "save_preset", keys: ["name", "studioState"] },
  { name: "rename_preset", keys: ["oldName", "newName"] },
  { name: "delete_preset", keys: ["name"] },
  { name: "get_settings", keys: [] },
  { name: "set_settings", keys: ["settings"] },
  { name: "push_recent", keys: ["path"] },
  { name: "get_session", keys: [] },
  { name: "set_session", keys: ["session"] },
  { name: "config_dir", keys: [] },
];

describe("the IPC bridge", () => {
  it("calls every command with the expected argument keys", async () => {
    const state = { values: { saturation: 1 }, enabled: { color: true } };
    const settings = {
      preview_max_size: 1024,
      export_quality: 95,
      preserve_exif: false,
      last_export_dir: null,
      theme: "dark",
      recent_files: [],
    };

    await ipc.getSchema();
    await ipc.openImage("/tmp/a.png");
    await ipc.closeImage();
    await ipc.renderPreview(state, 1024);
    await ipc.renderPresetThumbnail("nord", 128);
    await ipc.exportImage(state, "/tmp/a.png", 90, true);
    await ipc.listPresets();
    await ipc.loadPreset("nord");
    await ipc.savePreset("mine", state);
    await ipc.renamePreset("old", "new");
    await ipc.deletePreset("mine");
    await ipc.getSettings();
    await ipc.setSettings(settings);
    await ipc.pushRecent("/tmp/a.png");
    await ipc.getSession();
    await ipc.setSession({
      schema: "cyberpunk-studio/1",
      image: "/tmp/a.png",
      values: { saturation: 1 },
      enabled: { color: true },
      view: { mode: "wipe", zoom: 1, fit: true, wipe: 0.5, focus: false },
    });
    await ipc.configDir();

    const calls = invoke.mock.calls as [string, Record<string, unknown>?][];
    expect(calls).toHaveLength(COMMANDS.length);

    calls.forEach(([command, args], index) => {
      expect(command).toBe(COMMANDS[index].name);
      expect(Object.keys(args ?? {}).sort()).toEqual([...COMMANDS[index].keys].sort());
    });
  });
});
