/**
 * The toolbar: file actions, history, the comparison mode and the view
 * controls.
 */

import {
  Columns2,
  Eye,
  Focus,
  Image as ImageIcon,
  Maximize,
  Minus,
  Plus,
  Redo2,
  Save,
  Square,
  Undo2,
  Upload,
  Wand2,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { Mark } from "@/components/app/mark";
import { useStudio } from "@/state/store";
import { PREVIEW_SIZES, type PreviewQuality, type ViewMode } from "@/lib/types";

/** The quality preset that matches a preview size. */
function qualityOf(maxSize: number): PreviewQuality {
  if (maxSize <= 768) return "fast";
  if (maxSize <= 1152) return "balanced";
  return "accurate";
}

/** A keyboard shortcut, set like a key on the desk. */
function Keycap({ children }: { children: string }) {
  return (
    <span className="ml-2 rounded border border-background/25 px-1 py-0.5 font-mono text-[10px] leading-none text-background/70">
      {children}
    </span>
  );
}

interface ToolbarProps {
  onOpen: () => void;
  onExport: () => void;
  onSavePreset: () => void;
}

const MODES: { value: ViewMode; label: string; icon: typeof Eye }[] = [
  { value: "wipe", label: "Wipe", icon: Columns2 },
  { value: "side_by_side", label: "Split", icon: Square },
  { value: "processed", label: "Processed", icon: Wand2 },
  { value: "original", label: "Original", icon: Eye },
];

export function Toolbar({ onOpen, onExport, onSavePreset }: ToolbarProps) {
  const view = useStudio((store) => store.view);
  const setView = useStudio((store) => store.setView);
  const undo = useStudio((store) => store.undo);
  const redo = useStudio((store) => store.redo);
  const past = useStudio((store) => store.past.length);
  const future = useStudio((store) => store.future.length);
  const settings = useStudio((store) => store.settings);
  const updateSettings = useStudio((store) => store.updateSettings);
  const image = useStudio((store) => store.image);

  const zoomPercent = Math.round((view.fit ? 1 : view.zoom) * 100);

  return (
    <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border bg-card px-3">
      <div className="flex items-center gap-2 pr-1">
        <Mark className="size-4 text-muted-foreground" />
        <span className="hidden text-sm font-medium sm:inline">Cyberpunk Studio</span>
      </div>

      <Separator orientation="vertical" className="h-6" />

      <Tooltip>
        <TooltipTrigger asChild>
          <Button size="sm" variant="ghost" className="h-8" onClick={onOpen}>
            <Upload className="size-4" />
            Open image
          </Button>
        </TooltipTrigger>
        <TooltipContent>
          Open image
          <Keycap>Ctrl O</Keycap>
        </TooltipContent>
      </Tooltip>

      <Tooltip>
        <TooltipTrigger asChild>
          <Button size="sm" variant="ghost" className="h-8" onClick={onExport} disabled={!image}>
            <ImageIcon className="size-4" />
            Export
          </Button>
        </TooltipTrigger>
        <TooltipContent>
          Export
          <Keycap>Ctrl E</Keycap>
        </TooltipContent>
      </Tooltip>

      <Tooltip>
        <TooltipTrigger asChild>
          <Button size="sm" variant="ghost" className="h-8" onClick={onSavePreset} disabled={!image}>
            <Save className="size-4" />
            Save preset
          </Button>
        </TooltipTrigger>
        <TooltipContent>
          Save the current settings as a preset
          <Keycap>Ctrl S</Keycap>
        </TooltipContent>
      </Tooltip>

      <Separator orientation="vertical" className="h-6" />

      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon"
            variant="ghost"
            className="size-8"
            onClick={undo}
            disabled={past === 0}
          >
            <Undo2 className="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent>
          Undo
          <Keycap>Ctrl Z</Keycap>
        </TooltipContent>
      </Tooltip>

      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon"
            variant="ghost"
            className="size-8"
            onClick={redo}
            disabled={future === 0}
          >
            <Redo2 className="size-4" />
          </Button>
        </TooltipTrigger>
        <TooltipContent>
          Redo
          <Keycap>Ctrl Y</Keycap>
        </TooltipContent>
      </Tooltip>

      <Separator orientation="vertical" className="h-6" />

      <div className="flex items-center gap-1 rounded-md border border-border p-1">
        {MODES.map((mode) => {
          const Icon = mode.icon;
          const active = view.mode === mode.value;
          return (
            <Tooltip key={mode.value}>
              <TooltipTrigger asChild>
                <Button
                  size="icon"
                  variant="ghost"
                  className={`size-7 ${active ? "bg-accent text-foreground" : "text-muted-foreground"}`}
                  onClick={() => setView({ mode: mode.value })}
                  aria-pressed={active}
                >
                  <Icon className="size-4" />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{mode.label}</TooltipContent>
            </Tooltip>
          );
        })}
      </div>

      <Separator orientation="vertical" className="h-6" />

      <div className="flex items-center gap-1">
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className="size-8"
              onClick={() => setView({ fit: false, zoom: Math.max(0.1, (view.fit ? 1 : view.zoom) / 1.2) })}
            >
              <Minus className="size-4" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            Zoom out
            <Keycap>Ctrl −</Keycap>
          </TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <button
              type="button"
              className="w-14 rounded text-center font-mono text-xs tabular-nums text-muted-foreground hover:text-foreground"
              onClick={() => setView({ fit: true })}
            >
              {zoomPercent}%
            </button>
          </TooltipTrigger>
          <TooltipContent>
            Fit to the window
            <Keycap>Ctrl 0</Keycap>
          </TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className="size-8"
              onClick={() => setView({ fit: false, zoom: Math.min(8, (view.fit ? 1 : view.zoom) * 1.2) })}
            >
              <Plus className="size-4" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            Zoom in
            <Keycap>Ctrl +</Keycap>
          </TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className="size-8"
              onClick={() => setView({ fit: false, zoom: 1 })}
            >
              <Maximize className="size-4" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            Actual size
            <Keycap>Ctrl 1</Keycap>
          </TooltipContent>
        </Tooltip>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className={`size-8 ${view.focus ? "bg-accent text-foreground" : "text-muted-foreground"}`}
              onClick={() => setView({ focus: !view.focus })}
              aria-pressed={view.focus}
            >
              <Focus className="size-4" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>
            Focus mode
            <Keycap>F11</Keycap>
          </TooltipContent>
        </Tooltip>
      </div>

      <div className="flex-1" />

      <Select
        value={qualityOf(settings.preview_max_size)}
        onValueChange={(value) => {
          updateSettings({ preview_max_size: PREVIEW_SIZES[value as PreviewQuality] });
        }}
      >
        <SelectTrigger className="h-8 w-32 text-xs">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="fast" className="text-xs">
            Fast preview
          </SelectItem>
          <SelectItem value="balanced" className="text-xs">
            Balanced
          </SelectItem>
          <SelectItem value="accurate" className="text-xs">
            Accurate
          </SelectItem>
        </SelectContent>
      </Select>
    </header>
  );
}
