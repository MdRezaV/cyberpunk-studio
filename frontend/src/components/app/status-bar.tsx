/**
 * The status bar: the current state of the workspace.
 */

import { Loader2 } from "lucide-react";
import { useStudio } from "@/state/store";

export function StatusBar() {
  const status = useStudio((store) => store.status);
  const image = useStudio((store) => store.image);
  const rendering = useStudio((store) => store.rendering);
  const previewDuration = useStudio((store) => store.previewDuration);
  const view = useStudio((store) => store.view);

  const zoom = Math.round((view.fit ? 1 : view.zoom) * 100);

  return (
    <footer className="flex h-7 shrink-0 items-center gap-4 border-t border-border bg-card/60 px-3 text-[11px] text-muted-foreground">
      <span className="flex min-w-0 items-center gap-1.5">
        {rendering ? <Loader2 className="size-4 shrink-0 animate-spin" /> : null}
        <span className="truncate">{status}</span>
      </span>
      <span className="flex-1" />
      {image ? (
        <>
          <span className="tabular-nums">
            {image.width} × {image.height}
          </span>
          <span className="tabular-nums">{zoom}%</span>
          {previewDuration > 0 ? (
            <span className="tabular-nums">{previewDuration} ms</span>
          ) : null}
        </>
      ) : null}
    </footer>
  );
}
