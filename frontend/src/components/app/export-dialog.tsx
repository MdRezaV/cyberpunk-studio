/**
 * The export dialog: format, quality, EXIF and the target file.
 */

import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { exists } from "@tauri-apps/plugin-fs";
import { FileDown, FolderOpen } from "lucide-react";
import { toast } from "sonner";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import * as ipc from "@/lib/ipc";
import { useStudio } from "@/state/store";

type ExportFormat = "png" | "jpeg" | "webp";

const FORMATS: { value: ExportFormat; label: string; extension: string }[] = [
  { value: "png", label: "PNG (lossless)", extension: "png" },
  { value: "jpeg", label: "JPEG", extension: "jpg" },
  { value: "webp", label: "WebP", extension: "webp" },
];

interface ExportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function ExportDialog({ open, onOpenChange }: ExportDialogProps) {
  const state = useStudio((store) => store.state);
  const image = useStudio((store) => store.image);
  const settings = useStudio((store) => store.settings);
  const updateSettings = useStudio((store) => store.updateSettings);
  const setStatus = useStudio((store) => store.setStatus);

  const [format, setFormat] = useState<ExportFormat>("png");
  const [quality, setQuality] = useState(settings.export_quality);
  const [preserveExif, setPreserveExif] = useState(settings.preserve_exif);
  const [target, setTarget] = useState<string | null>(null);
  const [overwrite, setOverwrite] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setQuality(settings.export_quality);
    setPreserveExif(settings.preserve_exif);
    setTarget(null);
  }, [open, settings.export_quality, settings.preserve_exif]);

  const suggestedName = image
    ? `${image.name.replace(/\.[^.]+$/, "")}-cyberpunk.${FORMATS.find((entry) => entry.value === format)?.extension ?? "png"}`
    : "cyberpunk.png";

  const chooseTarget = async () => {
    const result = await save({
      defaultPath: target ?? suggestedName,
      filters: [
        {
          name: FORMATS.find((entry) => entry.value === format)?.label ?? "Image",
          extensions: [FORMATS.find((entry) => entry.value === format)?.extension ?? "png"],
        },
      ],
    });
    if (typeof result === "string") setTarget(result);
  };

  const write = async (path: string) => {
    setBusy(true);
    try {
      const info = await ipc.exportImage(state, path, quality, preserveExif);
      setStatus(`Exported to ${info.path}`);
      toast.success("Export finished", {
        description: `${info.path} (${Math.round(info.bytes / 1024)} kB)`,
      });
      await updateSettings({
        export_quality: quality,
        preserve_exif: preserveExif,
        last_export_dir: path.slice(0, Math.max(0, path.lastIndexOf("/"))) || null,
      });
      onOpenChange(false);
    } catch (error) {
      toast.error("Export failed", { description: String(error) });
    } finally {
      setBusy(false);
    }
  };

  const startExport = async () => {
    if (!target) {
      await chooseTarget();
      return;
    }
    if (await exists(target)) {
      setOverwrite(target);
      return;
    }
    await write(target);
  };

  const qualityApplies = format !== "png";

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Export image</DialogTitle>
            <DialogDescription>
              The image is rendered at the full resolution of the source.
            </DialogDescription>
          </DialogHeader>

          <div className="space-y-4">
            <div className="space-y-2">
              <Label>Format</Label>
              <Select value={format} onValueChange={(value) => setFormat(value as ExportFormat)}>
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {FORMATS.map((entry) => (
                    <SelectItem key={entry.value} value={entry.value}>
                      {entry.label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            {qualityApplies ? (
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <Label htmlFor="export-quality">Quality</Label>
                  <span className="text-xs tabular-nums text-muted-foreground">{quality}%</span>
                </div>
                <Slider
                  id="export-quality"
                  value={[quality]}
                  min={10}
                  max={100}
                  step={1}
                  onValueChange={([value]) => setQuality(value)}
                />
              </div>
            ) : null}

            <div className="flex items-center justify-between rounded-md border border-border px-3 py-2">
              <Label htmlFor="preserve-exif" className="text-xs font-normal">
                Keep the EXIF metadata
              </Label>
              <Switch
                id="preserve-exif"
                checked={preserveExif}
                onCheckedChange={setPreserveExif}
              />
            </div>

            <div className="space-y-2">
              <Label>Target file</Label>
              <div className="flex items-center gap-2">
                <Button
                  variant="outline"
                  size="sm"
                  className="flex-1 justify-start font-normal"
                  onClick={chooseTarget}
                >
                  <FolderOpen className="mr-2 h-3.5 w-3.5" />
                  <span className="truncate">{target ?? "Choose a file..."}</span>
                </Button>
              </div>
            </div>
          </div>

          <DialogFooter>
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              Cancel
            </Button>
            <Button onClick={startExport} disabled={busy || !image}>
              <FileDown className="mr-1.5 h-3.5 w-3.5" />
              {busy ? "Exporting..." : "Export"}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <AlertDialog
        open={overwrite !== null}
        onOpenChange={(next) => {
          if (!next) setOverwrite(null);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Overwrite the file?</AlertDialogTitle>
            <AlertDialogDescription>
              {overwrite} already exists. It will be replaced by the exported image.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                const path = overwrite;
                setOverwrite(null);
                if (path) void write(path);
              }}
            >
              Overwrite
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
