/**
 * Tests for the studio store: undo/redo, coalescing and preset handling.
 */

import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/ipc", () => ({
  getSchema: vi.fn(),
  getSettings: vi.fn(),
  listPresets: vi.fn(),
  loadPreset: vi.fn(),
  savePreset: vi.fn(),
  setSettings: vi.fn(),
  pushRecent: vi.fn(),
  openImage: vi.fn(),
  closeImage: vi.fn(),
  renderPreview: vi.fn(),
  renderPresetThumbnail: vi.fn(),
  exportImage: vi.fn(),
  renamePreset: vi.fn(),
  deletePreset: vi.fn(),
  configDir: vi.fn(),
  getSession: vi.fn().mockResolvedValue(null),
  setSession: vi.fn(),
}));

import * as ipc from "@/lib/ipc";
import { useStudio } from "@/state/store";
import type { Schema } from "@/lib/types";

const schema: Schema = {
  version: "cyberpunk-studio/1",
  groups: [
    {
      id: "color",
      title: "Color & Saturation",
      description: "",
      icon: "color",
      default_enabled: true,
      accent: "cyan",
      params: [
        {
          key: "saturation",
          label: "Saturation",
          kind: "float",
          group: "color",
          minimum: 0,
          maximum: 5,
          step: 0.01,
          decimals: 2,
          unit: "",
          default: 1,
          neutral: 1,
          choices: [],
          description: "",
          advanced: false,
          engine_target: "",
          placeholder: "",
        },
      ],
    },
    {
      id: "posterize",
      title: "Posterize",
      description: "",
      icon: "posterize",
      default_enabled: false,
      accent: "violet",
      params: [
        {
          key: "posterize",
          label: "Bit Depth",
          kind: "int",
          group: "posterize",
          minimum: 1,
          maximum: 8,
          step: 1,
          decimals: 0,
          unit: "bits",
          default: null,
          neutral: null,
          choices: [],
          description: "",
          advanced: false,
          engine_target: "",
          placeholder: "",
        },
      ],
    },
  ],
};

beforeEach(async () => {
  vi.clearAllMocks();
  vi.mocked(ipc.getSchema).mockResolvedValue(schema);
  vi.mocked(ipc.getSettings).mockResolvedValue({
    preview_max_size: 1024,
    export_quality: 95,
    preserve_exif: false,
    last_export_dir: null,
    theme: "dark",
    recent_files: [],
  });
  vi.mocked(ipc.listPresets).mockResolvedValue([]);
  vi.mocked(ipc.setSettings).mockResolvedValue(undefined);
  useStudio.setState({
    schema: null,
    state: { values: {}, enabled: {} },
    past: [],
    future: [],
    lastEdit: null,
    image: null,
    originalUrl: null,
    previewUrl: null,
    presets: [],
    status: "Ready",
    view: { mode: "wipe", zoom: 1, fit: true, wipe: 0.5, focus: false },
  });
  await useStudio.getState().init();
});

describe("the studio store", () => {
  it("builds the initial state from the schema", () => {
    const state = useStudio.getState().state;
    expect(state.values.saturation).toBe(1);
    expect(state.enabled.color).toBe(true);
    expect(state.enabled.posterize).toBe(false);
  });

  it("records an undo step for every edit", () => {
    const store = useStudio.getState();
    store.setValue("saturation", 2);
    expect(useStudio.getState().state.values.saturation).toBe(2);
    expect(useStudio.getState().past.length).toBe(1);

    useStudio.getState().undo();
    expect(useStudio.getState().state.values.saturation).toBe(1);
    expect(useStudio.getState().future.length).toBe(1);

    useStudio.getState().redo();
    expect(useStudio.getState().state.values.saturation).toBe(2);
  });

  it("coalesces quick edits of the same control", () => {
    const store = useStudio.getState();
    store.setValue("saturation", 1.5);
    store.setValue("saturation", 2);
    store.setValue("saturation", 2.5);
    expect(useStudio.getState().past.length).toBe(1);

    useStudio.getState().undo();
    expect(useStudio.getState().state.values.saturation).toBe(1);
  });

  it("resets a group to the schema defaults", () => {
    const store = useStudio.getState();
    store.setValue("saturation", 3);
    store.resetGroup("color");
    expect(useStudio.getState().state.values.saturation).toBe(1);
  });

  it("resets everything", () => {
    const store = useStudio.getState();
    store.setValue("saturation", 3);
    store.setGroupEnabled("color", false);
    store.resetAll();
    expect(useStudio.getState().state.values.saturation).toBe(1);
    expect(useStudio.getState().state.enabled.color).toBe(true);
  });

  it("does not request the schema twice when it is started twice", async () => {
    // Pretend the studio has not been initialised yet.
    useStudio.setState({ schema: null });
    vi.mocked(ipc.getSchema).mockClear();
    vi.mocked(ipc.getSettings).mockClear();
    vi.mocked(ipc.listPresets).mockClear();

    await Promise.all([useStudio.getState().init(), useStudio.getState().init()]);

    expect(ipc.getSchema).toHaveBeenCalledTimes(1);
    expect(ipc.getSettings).toHaveBeenCalledTimes(1);
    expect(ipc.listPresets).toHaveBeenCalledTimes(1);
  });

  it("applies a preset and keeps it undoable", async () => {
    vi.mocked(ipc.loadPreset).mockResolvedValue({
      values: { saturation: 4 },
      enabled: { color: true },
    });
    await useStudio.getState().applyPreset("neon");
    expect(useStudio.getState().state.values.saturation).toBe(4);
    expect(useStudio.getState().past.length).toBe(1);
  });
});
