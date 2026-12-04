/**
 * The session: the state of the studio that survives a restart.
 */

import { describe, expect, it } from "vitest";

import {
  defaultView,
  sessionFrom,
  stateFromSession,
  viewFromSession,
} from "@/lib/session";
import type { Schema, SessionDocument } from "@/lib/types";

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
          maximum: 2,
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
          key: "bits",
          label: "Bits",
          kind: "int",
          group: "posterize",
          minimum: 1,
          maximum: 8,
          step: 1,
          decimals: 0,
          unit: "bits",
          default: 3,
          neutral: 8,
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

const session: SessionDocument = {
  schema: "cyberpunk-studio/1",
  image: "/tmp/night-market.png",
  values: { saturation: 1.4, bits: 2 },
  enabled: { color: true, posterize: true },
  view: { mode: "side_by_side", zoom: 2, fit: false, wipe: 0.25, focus: false },
};

describe("the session", () => {
  it("keeps the picture, the values and the view", () => {
    const document = sessionFrom(
      "cyberpunk-studio/1",
      "/tmp/night-market.png",
      { values: { saturation: 1.4 }, enabled: { color: true } },
      { mode: "wipe", zoom: 1, fit: true, wipe: 0.5, focus: false },
    );

    expect(document.image).toBe("/tmp/night-market.png");
    expect(document.values.saturation).toBe(1.4);
    expect(document.enabled.color).toBe(true);
    expect(document.view.mode).toBe("wipe");
  });

  it("puts the saved values back into the schema", () => {
    const state = stateFromSession(schema, session);

    expect(state.values.saturation).toBe(1.4);
    expect(state.values.bits).toBe(2);
    expect(state.enabled.posterize).toBe(true);
  });

  it("drops the values the schema does not know", () => {
    const stale: SessionDocument = {
      ...session,
      values: { saturation: 1.4, retired_knob: 3 },
      enabled: { color: true, retired_group: true },
    };

    const state = stateFromSession(schema, stale);

    expect(state.values.saturation).toBe(1.4);
    expect("retired_knob" in state.values).toBe(false);
    expect("retired_group" in state.enabled).toBe(false);
  });

  it("keeps the default of a parameter the session does not have", () => {
    const partial: SessionDocument = { ...session, values: { bits: 5 } };

    const state = stateFromSession(schema, partial);

    expect(state.values.bits).toBe(5);
    expect(state.values.saturation).toBe(1);
  });

  it("reads the view back", () => {
    const view = viewFromSession(session);

    expect(view.mode).toBe("side_by_side");
    expect(view.zoom).toBe(2);
    expect(view.fit).toBe(false);
    expect(view.wipe).toBe(0.25);
  });

  it("refuses a view the studio does not know", () => {
    const broken: SessionDocument = {
      ...session,
      view: { ...defaultView(), mode: "hologram" as never, zoom: 900, wipe: 4 },
    };

    const view = viewFromSession(broken);

    expect(view.mode).toBe("wipe");
    expect(view.zoom).toBe(8);
    expect(view.wipe).toBe(1);
  });
});
