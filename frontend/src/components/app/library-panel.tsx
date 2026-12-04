/**
 * The library panel: the built-in presets, the custom presets and the recent
 * files.
 */

import { useEffect, useMemo, useState } from "react";
import { MoreVertical, Pencil, Search, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import * as ipc from "@/lib/ipc";
import { useStudio } from "@/state/store";

/** Cached preset thumbnails, keyed by preset name. */
const thumbnailCache = new Map<string, string>();
/** In-flight thumbnail requests, so a remount reuses the running request. */
const thumbnailPending = new Map<string, Promise<string>>();

function requestThumbnail(name: string): Promise<string> {
  const running = thumbnailPending.get(name);
  if (running) return running;

  const request = ipc
    .renderPresetThumbnail(name, 128)
    .then((bytes) => {
      const blob = new Blob([new Uint8Array(bytes)], { type: "image/png" });
      const objectUrl = URL.createObjectURL(blob);
      thumbnailCache.set(name, objectUrl);
      return objectUrl;
    })
    .finally(() => {
      thumbnailPending.delete(name);
    });

  thumbnailPending.set(name, request);
  return request;
}

function usePresetThumbnail(name: string, builtin: boolean) {
  const [url, setUrl] = useState<string | null>(thumbnailCache.get(name) ?? null);

  useEffect(() => {
    if (!builtin) return;
    const cached = thumbnailCache.get(name);
    if (cached) {
      setUrl(cached);
      return;
    }
    let cancelled = false;
    requestThumbnail(name)
      .then((objectUrl) => {
        if (!cancelled) setUrl(objectUrl);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [name, builtin]);

  return url;
}

/**
 * The engine keys read like file names; the studio shows them like names.
 * "clean_sharp" becomes "Clean sharp".
 */
function presetLabel(name: string): string {
  return name
    .split(/[_-]/)
    .filter(Boolean)
    .map((word, index) =>
      index === 0 ? word.charAt(0).toUpperCase() + word.slice(1) : word,
    )
    .join(" ");
}

interface LibraryPanelProps {
  onOpenPath: (path: string) => void;
  onSavePreset: () => void;
  onRenamePreset: (name: string) => void;
  onDeletePreset: (name: string) => void;
}

export function LibraryPanel({
  onOpenPath,
  onSavePreset,
  onRenamePreset,
  onDeletePreset,
}: LibraryPanelProps) {
  const presets = useStudio((store) => store.presets);
  const settings = useStudio((store) => store.settings);
  const applyPreset = useStudio((store) => store.applyPreset);
  const [filter, setFilter] = useState("");

  const visible = useMemo(() => {
    const needle = filter.trim().toLowerCase();
    if (!needle) return presets;
    return presets.filter((preset) => preset.name.toLowerCase().includes(needle));
  }, [presets, filter]);

  const builtins = visible.filter((preset) => preset.builtin);
  const custom = visible.filter((preset) => !preset.builtin);

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="border-b border-border px-3 py-3">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            placeholder="Search presets"
            className="h-8 pl-8 text-xs"
          />
        </div>
      </div>

      <ScrollArea className="min-h-0 flex-1">
        <div className="space-y-6 px-3 py-4">
          <section>
            <h2 className="mb-2 text-xs font-medium text-muted-foreground">Built-in looks</h2>
            <div className="grid grid-cols-2 gap-2">
              {builtins.map((preset) => (
                <PresetCard
                  key={preset.name}
                  name={preset.name}
                  onApply={() => applyPreset(preset.name)}
                />
              ))}
            </div>
          </section>

          <section>
            <div className="mb-2 flex items-center justify-between">
              <h2 className="text-xs font-medium text-muted-foreground">Custom presets</h2>
              <Button variant="ghost" size="sm" className="h-6 px-2 text-xs" onClick={onSavePreset}>
                New preset
              </Button>
            </div>
            {custom.length === 0 ? (
              <p className="rounded-md border border-dashed border-border px-3 py-4 text-center text-xs text-muted-foreground">
                No custom presets yet. Adjust the effects and save the result.
              </p>
            ) : (
              <ul className="space-y-1">
                {custom.map((preset) => (
                  <li key={preset.name} className="group flex items-center gap-1">
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-8 flex-1 justify-start px-2 text-xs font-normal"
                      onClick={() => applyPreset(preset.name)}
                    >
                      {preset.name}
                    </Button>
                    <DropdownMenu>
                      <DropdownMenuTrigger asChild>
                        <Button
                          variant="ghost"
                          size="icon"
                          className="size-8 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
                        >
                          <MoreVertical className="size-4" />
                          <span className="sr-only">Preset actions</span>
                        </Button>
                      </DropdownMenuTrigger>
                      <DropdownMenuContent align="end">
                        <DropdownMenuItem onSelect={() => onRenamePreset(preset.name)}>
                          <Pencil className="mr-2 size-4" />
                          Rename
                        </DropdownMenuItem>
                        <DropdownMenuItem
                          className="text-destructive"
                          onSelect={() => onDeletePreset(preset.name)}
                        >
                          <Trash2 className="mr-2 size-4" />
                          Delete
                        </DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <Separator />

          <section>
            <h2 className="mb-2 text-xs font-medium text-muted-foreground">Recent</h2>
            {settings.recent_files.length === 0 ? (
              <p className="text-xs text-muted-foreground">Nothing opened yet</p>
            ) : (
              <ul className="space-y-1">
                {settings.recent_files.map((path) => (
                  <li key={path}>
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-8 w-full justify-start px-2 text-xs font-normal text-muted-foreground"
                      onClick={() => onOpenPath(path)}
                      title={path}
                    >
                      <span className="truncate">{fileName(path)}</span>
                    </Button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      </ScrollArea>
    </div>
  );
}

function PresetCard({ name, onApply }: { name: string; onApply: () => void }) {
  const url = usePresetThumbnail(name, true);
  return (
    <button
      type="button"
      onClick={onApply}
      className="group overflow-hidden rounded-md border border-border bg-card text-left transition-colors hover:border-foreground/25 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
    >
      <div className="aspect-square w-full bg-black">
        {url ? (
          <img src={url} alt="" className="h-full w-full object-cover" />
        ) : (
          <div className="h-full w-full bg-muted" />
        )}
      </div>
      <div className="px-2 py-1.5">
        <p className="truncate text-xs font-medium text-muted-foreground group-hover:text-foreground">
          {presetLabel(name)}
        </p>
      </div>
    </button>
  );
}

function fileName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}
