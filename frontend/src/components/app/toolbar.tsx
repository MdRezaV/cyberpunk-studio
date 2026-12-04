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
  Scan,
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
import { useStudio } from "@/state/store";
import { PREVIEW_SIZES, type PreviewQuality, type ViewMode } from "@/lib/types";

/** The quality preset that matches a preview size. */
function qualityOf(maxSize: number): PreviewQuality {
  if (maxSize <= 768) return "fast";
  if (maxSize <= 1152) return "balanced";
  return "accurate";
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
    <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border bg-card/60 px-3">
      <div className="flex items-center gap-2 pr-1">
        <Scan className="h-4 w-4 text-chart-cyan" />
        <span className="neon-text hidden text-xs font-semibold tracking-[0.18em] uppercase sm:inline">
          Cyberpunk Studio
        </span>
      </div>

      <Separator orientation="vertical" className="h-6" />

      <Button size="sm" variant="ghost" className="h-8" onClick={onOpen} title="Open image (Ctrl+O)">
        <Upload className="mr-1.5 h-3.5 w-3.5" />
        Open
      </Button>
      <Button size="sm" variant="ghost" className="h-8" onClick={onExport} disabled={!image} title="Export (Ctrl+E)">
        <ImageIcon className="mr-1.5 h-3.5 w-3.5" />
        Export
      </Button>
      <Button
        size="sm"
        variant="ghost"
        className="h-8"
        onClick={onSavePreset}
        disabled={!image}
        title="Save the current settings as a preset (Ctrl+S)"
      >
        <Save className="mr-1.5 h-3.5 w-3.5" />
        Preset
      </Button>

      <Separator orientation="vertical" className="h-6" />

      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon"
            variant="ghost"
            className="h-8 w-8"
            onClick={undo}
            disabled={past === 0}
            title="Undo (Ctrl+Z)"
          >
            <Undo2 className="h-3.5 w-3.5" />
          </Button>
        </TooltipTrigger>
        <TooltipContent>Undo</TooltipContent>
      </Tooltip>

      <Tooltip>
        <TooltipTrigger asChild>
          <Button
            size="icon"
            variant="ghost"
            className="h-8 w-8"
            onClick={redo}
            disabled={future === 0}
            title="Redo (Ctrl+Y)"
          >
            <Redo2 className="h-3.5 w-3.5" />
          </Button>
        </TooltipTrigger>
        <TooltipContent>Redo</TooltipContent>
      </Tooltip>

      <Separator orientation="vertical" className="h-6" />

      <div className="flex items-center gap-0.5 rounded-md border border-border p-0.5">
        {MODES.map((mode) => {
          const Icon = mode.icon;
          const active = view.mode === mode.value;
          return (
            <Tooltip key={mode.value}>
              <TooltipTrigger asChild>
                <Button
                  size="icon"
                  variant={active ? "secondary" : "ghost"}
                  className={`h-7 w-7 ${active ? "text-chart-cyan" : ""}`}
                  onClick={() => setView({ mode: mode.value })}
                  title={mode.label}
                >
                  <Icon className="h-3.5 w-3.5" />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{mode.label}</TooltipContent>
            </Tooltip>
          );
        })}
      </div>

      <Separator orientation="vertical" className="h-6" />

      <div className="flex items-center gap-0.5">
        <Button
          size="icon"
          variant="ghost"
          className="h-8 w-8"
          onClick={() => setView({ fit: false, zoom: Math.max(0.1, (view.fit ? 1 : view.zoom) / 1.2) })}
          title="Zoom out (Ctrl+-)"
        >
          <Minus className="h-3.5 w-3.5" />
        </Button>
        <button
          type="button"
          className="w-14 text-center text-[11px] tabular-nums text-muted-foreground hover:text-foreground"
          onClick={() => setView({ fit: true })}
          title="Fit to the window (Ctrl+0)"
        >
          {zoomPercent}%
        </button>
        <Button
          size="icon"
          variant="ghost"
          className="h-8 w-8"
          onClick={() => setView({ fit: false, zoom: Math.min(8, (view.fit ? 1 : view.zoom) * 1.2) })}
          title="Zoom in (Ctrl++)"
        >
          <Plus className="h-3.5 w-3.5" />
        </Button>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className="h-8 w-8"
              onClick={() => setView({ fit: false, zoom: 1 })}
              title="Actual size (Ctrl+1)"
            >
              <Maximize className="h-3.5 w-3.5" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Actual size</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              size="icon"
              variant="ghost"
              className={`h-8 w-8 ${view.focus ? "text-chart-cyan" : ""}`}
              onClick={() => setView({ focus: !view.focus })}
              title="Focus mode (F11)"
            >
              <Focus className="h-3.5 w-3.5" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Focus mode</TooltipContent>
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
