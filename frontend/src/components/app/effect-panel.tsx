/**
 * The effect stack: every effect group of the engine, generated from the
 * schema.
 */

import { useState } from "react";
import { ChevronDown, RotateCcw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { ParamControl } from "@/components/app/param-control";
import { useStudio } from "@/state/store";
import type { EffectGroup } from "@/lib/types";

export function EffectPanel() {
  const schema = useStudio((store) => store.schema);
  const state = useStudio((store) => store.state);
  const setValue = useStudio((store) => store.setValue);
  const setGroupEnabled = useStudio((store) => store.setGroupEnabled);
  const resetGroup = useStudio((store) => store.resetGroup);
  const resetAll = useStudio((store) => store.resetAll);

  if (!schema) return null;

  const activeCount = schema.groups.filter((group) => state.enabled[group.id]).length;

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="flex h-11 shrink-0 items-center justify-between border-b border-border px-4">
        <div className="flex items-baseline gap-2">
          <h2 className="text-sm font-medium">Effect stack</h2>
          <span className="text-xs tabular-nums text-muted-foreground">
            {activeCount} of {schema.groups.length} enabled
          </span>
        </div>
        <Button
          variant="ghost"
          size="sm"
          className="h-7 px-2 text-xs text-muted-foreground"
          onClick={resetAll}
        >
          <RotateCcw className="size-4" />
          Reset all
        </Button>
      </div>

      <ScrollArea className="min-h-0 flex-1">
        <div className="space-y-2 px-3 py-3">
          {schema.groups.map((group) => (
            <EffectGroupCard
              key={group.id}
              group={group}
              enabled={state.enabled[group.id] ?? group.default_enabled}
              values={state.values}
              onToggle={(next) => setGroupEnabled(group.id, next)}
              onChange={(key, value) => setValue(key, value)}
              onReset={() => resetGroup(group.id)}
            />
          ))}
        </div>
      </ScrollArea>
    </div>
  );
}

interface EffectGroupCardProps {
  group: EffectGroup;
  enabled: boolean;
  values: Record<string, unknown>;
  onToggle: (enabled: boolean) => void;
  onChange: (key: string, value: never) => void;
  onReset: () => void;
}

function EffectGroupCard({
  group,
  enabled,
  values,
  onToggle,
  onChange,
  onReset,
}: EffectGroupCardProps) {
  const [open, setOpen] = useState(group.default_enabled);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const regular = group.params.filter((param) => !param.advanced);
  const advanced = group.params.filter((param) => param.advanced);

  return (
    <section
      className={`overflow-hidden rounded-md border transition-colors ${
        enabled ? "border-border bg-card/60" : "border-border/50 bg-card/20"
      }`}
    >
      <header className="group/header flex h-9 items-center gap-2 px-3">
        <Button
          variant="ghost"
          size="icon"
          className="size-6 shrink-0 text-muted-foreground"
          onClick={() => setOpen((value) => !value)}
          aria-label={open ? `Collapse ${group.title}` : `Expand ${group.title}`}
          aria-expanded={open}
        >
          <ChevronDown
            className={`size-4 transition-transform ${open ? "" : "-rotate-90"}`}
          />
        </Button>

        <h3
          className={`min-w-0 flex-1 truncate text-xs font-medium ${
            enabled ? "" : "text-muted-foreground"
          }`}
        >
          {group.title}
        </h3>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              className="size-6 text-muted-foreground opacity-0 transition-opacity focus-visible:opacity-100 group-hover/header:opacity-100 hover:opacity-100"
              onClick={onReset}
            >
              <RotateCcw className="size-4" />
            </Button>
          </TooltipTrigger>
          <TooltipContent>Reset the group</TooltipContent>
        </Tooltip>

        <Switch
          checked={enabled}
          onCheckedChange={onToggle}
          aria-label={`Toggle ${group.title}`}
        />
      </header>

      {open ? (
        <div className="border-t border-border/60 px-3 pb-3 pt-2">
          {regular.map((param) => (
            <ParamControl
              key={param.key}
              spec={param}
              value={values[param.key] as never}
              onChange={(value) => onChange(param.key, value as never)}
              onReset={() => onChange(param.key, param.default as never)}
            />
          ))}

          {advanced.length > 0 ? (
            <>
              <Separator className="my-2" />
              <Button
                variant="ghost"
                size="sm"
                className="h-6 w-full justify-start px-0 text-xs text-muted-foreground"
                onClick={() => setShowAdvanced((value) => !value)}
                aria-expanded={showAdvanced}
              >
                <ChevronDown
                  className={`size-4 transition-transform ${showAdvanced ? "" : "-rotate-90"}`}
                />
                Advanced
              </Button>
              {showAdvanced
                ? advanced.map((param) => (
                    <ParamControl
                      key={param.key}
                      spec={param}
                      value={values[param.key] as never}
                      onChange={(value) => onChange(param.key, value as never)}
                      onReset={() => onChange(param.key, param.default as never)}
                    />
                  ))
                : null}
            </>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
