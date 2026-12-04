/**
 * The studio shell: the toolbar, the library, the canvas and the effect stack.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { toast } from "sonner";
import { Canvas } from "@/components/app/canvas";
import { EffectPanel } from "@/components/app/effect-panel";
import { ExportDialog } from "@/components/app/export-dialog";
import { LibraryPanel } from "@/components/app/library-panel";
import { PresetDialog } from "@/components/app/preset-dialog";
import { StatusBar } from "@/components/app/status-bar";
import { Toolbar } from "@/components/app/toolbar";
import { usePreview } from "@/hooks/use-preview";
import { useSession } from "@/hooks/use-session";
import { useShortcuts } from "@/hooks/use-shortcuts";
import * as ipc from "@/lib/ipc";
import { useStudio } from "@/state/store";

export default function App() {
  const init = useStudio((store) => store.init);
  const state = useStudio((store) => store.state);
  const setImage = useStudio((store) => store.setImage);
  const setStatus = useStudio((store) => store.setStatus);
  const replaceSettings = useStudio((store) => store.replaceSettings);
  const refreshPresets = useStudio((store) => store.refreshPresets);
  const view = useStudio((store) => store.view);
  const applySession = useStudio((store) => store.applySession);

  const [exportOpen, setExportOpen] = useState(false);
  const [presetPrompt, setPresetPrompt] = useState<
    { mode: "save" } | { mode: "rename"; name: string } | null
  >(null);
  const [dragging, setDragging] = useState(false);
  const objectUrl = useRef<string | null>(null);

  usePreview();
  useSession();

  // Release the object URL of the previous original image.
  useEffect(() => {
    return () => {
      if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
    };
  }, []);

  const openPath = useCallback(
    async (path: string, quiet = false) => {
      try {
        const info = await ipc.openImage(path);
        setImage(info, null);

        // The original is shown next to the processed preview.
        try {
          const bytes = await readFile(path);
          if (objectUrl.current) URL.revokeObjectURL(objectUrl.current);
          const blob = new Blob([new Uint8Array(bytes)]);
          objectUrl.current = URL.createObjectURL(blob);
          setImage(info, objectUrl.current);
        } catch {
          // Without the original bytes the canvas falls back to the preview.
        }

        setStatus(`Opened ${info.name}`);
        replaceSettings(await ipc.getSettings());
        return true;
      } catch (error) {
        if (!quiet) {
          toast.error("Could not open the image", { description: String(error) });
          setStatus(`Could not open the image: ${String(error)}`);
        }
        return false;
      }
    },
    [setImage, setStatus, replaceSettings],
  );

  useEffect(() => {
    let cancelled = false;

    init()
      .then(async () => {
        const session = useStudio.getState().session;
        // Nothing to restore, or another mount got here first.
        if (!session || cancelled || useStudio.getState().sessionRestored) return;

        // The effect settings and the view come back first, so the picture
        // is graded with them right away.
        applySession(session);

        if (!session.image) return;
        const opened = await openPath(session.image, true);
        if (!opened && !cancelled) {
          setStatus("The last picture could not be opened");
        }
      })
      .catch((error) => {
        setStatus(`Could not start the studio: ${String(error)}`);
      });

    return () => {
      cancelled = true;
    };
  }, [init, setStatus, applySession, openPath]);


  const openFile = useCallback(async () => {
    const selected = await open({
      multiple: false,
      filters: [
        {
          name: "Images",
          extensions: ["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
        },
      ],
    });
    if (typeof selected === "string") await openPath(selected);
  }, [openPath]);

  // Drag & drop of image files onto the window.
  useEffect(() => {
    const webview = getCurrentWebview();
    const unlisten = webview.onDragDropEvent((event) => {
      if (event.payload.type === "over") {
        setDragging(true);
      } else if (event.payload.type === "leave") {
        setDragging(false);
      } else if (event.payload.type === "drop") {
        setDragging(false);
        const [path] = event.payload.paths;
        if (path) void openPath(path);
      }
    });
    return () => {
      void unlisten.then((dispose) => dispose());
    };
  }, [openPath]);

  const savePreset = useCallback(
    async (name: string) => {
      try {
        await ipc.savePreset(name, state);
        await refreshPresets();
        setStatus(`Preset saved: ${name}`);
        toast.success("Preset saved", { description: name });
      } catch (error) {
        toast.error("Could not save the preset", { description: String(error) });
      }
    },
    [state, refreshPresets, setStatus],
  );

  useShortcuts({
    open: () => void openFile(),
    export: () => setExportOpen(true),
    savePreset: () => setPresetPrompt({ mode: "save" }),
  });

  return (
    <div className="flex h-full flex-col overflow-hidden bg-background text-foreground">
      <Toolbar
        onOpen={() => void openFile()}
        onExport={() => setExportOpen(true)}
        onSavePreset={() => setPresetPrompt({ mode: "save" })}
      />

      <div className="flex min-h-0 flex-1">
        {view.focus ? null : (
          <aside className="hidden w-64 shrink-0 overflow-hidden border-r border-border md:block">
            <LibraryPanel
              onOpenPath={(path) => void openPath(path)}
              onSavePreset={() => setPresetPrompt({ mode: "save" })}
              onRenamePreset={(name) => setPresetPrompt({ mode: "rename", name })}
              onDeletePreset={async (name) => {
                try {
                  await ipc.deletePreset(name);
                  await refreshPresets();
                  setStatus(`Preset deleted: ${name}`);
                } catch (error) {
                  toast.error("Could not delete the preset", { description: String(error) });
                }
              }}
            />
          </aside>
        )}

        <main className="relative min-w-0 flex-1">
          <Canvas />
          {dragging ? (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center border-2 border-dashed border-primary/70 bg-background/70">
              <p className="text-sm font-medium text-primary">
                Drop the image to open it
              </p>
            </div>
          ) : null}
        </main>

        {view.focus ? null : (
          <aside className="hidden w-80 shrink-0 overflow-hidden border-l border-border lg:block">
            <EffectPanel />
          </aside>
        )}
      </div>

      <StatusBar />

      <ExportDialog open={exportOpen} onOpenChange={setExportOpen} />

      <PresetDialog
        open={presetPrompt !== null}
        title={
          presetPrompt?.mode === "rename" ? "Rename preset" : "Save preset"
        }
        description={
          presetPrompt?.mode === "rename"
            ? "Choose a new name for the preset."
            : "Store the current effect settings as a preset."
        }
        initialValue={presetPrompt?.mode === "rename" ? presetPrompt.name : ""}
        confirmLabel={presetPrompt?.mode === "rename" ? "Rename" : "Save"}
        onOpenChange={(open) => {
          if (!open) setPresetPrompt(null);
        }}
        onConfirm={(name) => {
          if (presetPrompt?.mode === "rename") {
            const oldName = presetPrompt.name;
            void ipc
              .renamePreset(oldName, name)
              .then(refreshPresets)
              .catch((error) =>
                toast.error("Could not rename the preset", { description: String(error) }),
              );
          } else {
            void savePreset(name);
          }
        }}
      />
    </div>
  );
}
