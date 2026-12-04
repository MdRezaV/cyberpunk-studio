/**
 * @vitest-environment jsdom
 *
 * The comparison divider is the one control the user drags to see a
 * difference, so it is pinned here: the divider must follow the pointer
 * across the picture, not across the canvas.
 */

import { beforeEach, describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";

import { Canvas } from "@/components/app/canvas";
import { useStudio } from "@/state/store";

// The browser APIs the canvas uses, which jsdom does not implement.
beforeEach(() => {
  class FakeResizeObserver {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  (globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver =
    FakeResizeObserver;

  Element.prototype.setPointerCapture = function setPointerCapture() {};
  Element.prototype.releasePointerCapture = function releasePointerCapture() {};
  Element.prototype.hasPointerCapture = function hasPointerCapture() {
    return false;
  };
});

/** The picture sits at 100 - 500 in the canvas, so it is not the canvas. */
function stageRect(): DOMRect {
  return {
    left: 100,
    right: 500,
    top: 0,
    bottom: 200,
    width: 400,
    height: 200,
    x: 100,
    y: 0,
    toJSON: () => ({}),
  } as DOMRect;
}

/** jsdom has no PointerEvent, so the pointer events are mouse events. */
function pointer(element: HTMLElement, type: string, clientX: number) {
  fireEvent(
    element,
    new MouseEvent(type, { clientX, bubbles: true, cancelable: true, button: 0 }),
  );
}

function renderCanvas() {
  useStudio.setState({
    image: { path: "/tmp/a.png", name: "a.png", width: 1600, height: 1000 },
    originalUrl: "original.png",
    previewUrl: "preview.png",
    view: { mode: "wipe", zoom: 1, fit: true, wipe: 0.5, focus: false },
  });

  const view = render(<Canvas />);
  const stage = screen.getByAltText("Original").parentElement as HTMLElement;
  stage.getBoundingClientRect = () => stageRect();
  return view;
}

describe("the comparison divider", () => {
  it("follows the pointer across the picture", () => {
    renderCanvas();
    const handle = document.querySelector("[data-wipe-handle]") as HTMLElement;

    pointer(handle, "pointerdown", 300);
    expect(useStudio.getState().view.wipe).toBeCloseTo(0.5);

    pointer(handle, "pointermove", 200);
    expect(useStudio.getState().view.wipe).toBeCloseTo(0.25);

    pointer(handle, "pointermove", 450);
    expect(useStudio.getState().view.wipe).toBeCloseTo(0.875);
  });

  it("stops moving once the pointer is released", () => {
    renderCanvas();
    const handle = document.querySelector("[data-wipe-handle]") as HTMLElement;

    pointer(handle, "pointerdown", 300);
    pointer(handle, "pointerup", 300);
    pointer(handle, "pointermove", 150);

    expect(useStudio.getState().view.wipe).toBeCloseTo(0.5);
  });

  it("moves with the arrow keys", () => {
    renderCanvas();
    const handle = document.querySelector("[data-wipe-handle]") as HTMLElement;

    fireEvent.keyDown(handle, { key: "ArrowRight" });
    expect(useStudio.getState().view.wipe).toBeCloseTo(0.51);

    fireEvent.keyDown(handle, { key: "ArrowLeft", shiftKey: true });
    expect(useStudio.getState().view.wipe).toBeCloseTo(0.41);
  });
});
