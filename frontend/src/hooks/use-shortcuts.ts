/**
 * The keyboard shortcuts of the studio.
 */

import { useEffect } from "react";
import { useStudio } from "@/state/store";

export interface ShortcutHandlers {
  open: () => void;
  export: () => void;
  savePreset: () => void;
}

export function useShortcuts(handlers: ShortcutHandlers): void {
  const undo = useStudio((store) => store.undo);
  const redo = useStudio((store) => store.redo);
  const resetAll = useStudio((store) => store.resetAll);
  const setView = useStudio((store) => store.setView);
  const view = useStudio((store) => store.view);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable);
      if (typing) return;

      const command = event.ctrlKey || event.metaKey;
      const key = event.key.toLowerCase();

      if (command) {
        switch (key) {
          case "o":
            event.preventDefault();
            handlers.open();
            return;
          case "e":
            event.preventDefault();
            handlers.export();
            return;
          case "s":
            event.preventDefault();
            handlers.savePreset();
            return;
          case "z":
            event.preventDefault();
            if (event.shiftKey) redo();
            else undo();
            return;
          case "y":
            event.preventDefault();
            redo();
            return;
          case "0":
            event.preventDefault();
            setView({ fit: true, zoom: 1 });
            return;
          case "1":
            event.preventDefault();
            setView({ fit: false, zoom: 1 });
            return;
          case "+":
          case "=":
            event.preventDefault();
            setView({ fit: false, zoom: Math.min(8, view.zoom * 1.2) });
            return;
          case "-":
            event.preventDefault();
            setView({ fit: false, zoom: Math.max(0.1, view.zoom / 1.2) });
            return;
          case "r":
            if (event.shiftKey) {
              event.preventDefault();
              resetAll();
            }
            return;
          default:
            return;
        }
      }

      switch (event.key) {
        case "F11":
          event.preventDefault();
          setView({ focus: !view.focus });
          break;
        case "c":
          setView({ mode: view.mode === "wipe" ? "processed" : "wipe" });
          break;
        case "o":
          setView({ mode: "original" });
          break;
        case "p":
          setView({ mode: "processed" });
          break;
        case "w":
          setView({ mode: "wipe" });
          break;
        default:
          break;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handlers, undo, redo, resetAll, setView, view]);
}
