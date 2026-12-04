/**
 * The effect stack: every effect group of the engine, generated from the
 * schema.
 */

import { useState } from "react";
import { ChevronDown, RotateCcw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
    <div className="flex h-full flex-col">
      <div className="flex items-center justify-between border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <h2 className="text-sm font-semibold tracking-wide uppercase">Effect stack</h2>
          <Badge variant="secondary" className="text-[10px] tabular-nums">
            {activeCount}/{schema.groups.length}
          </Badge>
        </div>
        <Button variant="ghost" size="sm" className="h-7 text-xs" onClick={resetAll}>
          <RotateCcw className="mr-1 h-3 w-3" />
          Reset all
        </Button>
      </div>

      <div className="cyber-scroll flex-1 overflow-y-auto px-3 py-2">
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
      className={`mb-2 overflow-hidden rounded-md border transition-colors ${
        enabled ? "border-border bg-card/60" : "border-border/50 bg-card/20"
      }`}
    >
      <header className="flex items-center gap-2 px-3 py-2">
        <Button
          variant="ghost"
          size="icon"
          className="h-6 w-6 shrink-0"
          onClick={() => setOpen((value) => !value)}
          aria-label={open ? "Collapse the group" : "Expand the group"}
        >
          <ChevronDown
            className={`h-3.5 w-3.5 transition-transform ${open ? "" : "-rotate-90"}`}
          />
        </Button>

        <div className="min-w-0 flex-1">
          <h3 className={`truncate text-xs font-semibold ${enabled ? "" : "text-muted-foreground"}`}>
            {group.title}
          </h3>
        </div>

        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              variant="ghost"
              size="icon"
              className="h-6 w-6 opacity-0 transition-opacity hover:opacity-100 group-hover:opacity-70"
              onClick={onReset}
              title="Reset the group"
            >
              <RotateCcw className="h-3 w-3" />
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
        <div className="border-t border-border/60 px-3 pb-2 pt-1">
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
              <Separator className="my-1" />
              <Button
                variant="ghost"
                size="sm"
                className="h-6 w-full justify-start px-0 text-[11px] text-muted-foreground"
                onClick={() => setShowAdvanced((value) => !value)}
              >
                <ChevronDown
                  className={`mr-1 h-3 w-3 transition-transform ${showAdvanced ? "" : "-rotate-90"}`}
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
