/**
 * The schema driven parameter control.
 *
 * Every control is generated from the parameter specification, so a new
 * effect never needs a hand written form.
 */

import { useEffect, useState } from "react";
import { RotateCcw } from "lucide-react";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import type { ParamSpec, ParamValue } from "@/lib/types";

interface ParamControlProps {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
  onReset: () => void;
}

export function ParamControl({ spec, value, onChange, onReset }: ParamControlProps) {
  const isModified = value !== spec.default;

  return (
    <div className="group/param space-y-1.5 py-1.5">
      <div className="flex items-center justify-between gap-2">
        <Label
          htmlFor={`param-${spec.key}`}
          className="text-xs font-medium text-muted-foreground"
          title={spec.description}
        >
          {spec.label}
          {spec.unit ? <span className="ml-1 text-[10px] opacity-60">{spec.unit}</span> : null}
        </Label>
        <div className="flex items-center gap-1">
          {spec.kind !== "bool" ? (
            <ValueReadout spec={spec} value={value} />
          ) : null}
          <Button
            variant="ghost"
            size="icon"
            className="h-6 w-6 opacity-0 transition-opacity group-hover/param:opacity-70 hover:opacity-100"
            onClick={onReset}
            disabled={!isModified}
            title="Reset to the default value"
          >
            <RotateCcw className="h-3 w-3" />
          </Button>
        </div>
      </div>

      <ControlBody spec={spec} value={value} onChange={onChange} />
    </div>
  );
}

function ValueReadout({ spec, value }: { spec: ParamSpec; value: ParamValue }) {
  if (value === null || value === undefined) {
    return <span className="text-[11px] tabular-nums text-muted-foreground">—</span>;
  }
  if (typeof value === "number") {
    const decimals = spec.decimals ?? 0;
    return (
      <span className="text-[11px] tabular-nums text-muted-foreground">
        {value.toFixed(decimals)}
      </span>
    );
  }
  if (typeof value === "boolean") {
    return <span className="text-[11px] tabular-nums text-muted-foreground">{value ? "on" : "off"}</span>;
  }
  return <span className="max-w-28 truncate text-[11px] tabular-nums text-muted-foreground">{value}</span>;
}

function ControlBody({
  spec,
  value,
  onChange,
}: {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
}) {
  switch (spec.kind) {
    case "int":
    case "float":
      return <NumericControl spec={spec} value={value} onChange={onChange} />;
    case "bool":
      return (
        <Switch
          id={`param-${spec.key}`}
          checked={value === true}
          onCheckedChange={(checked) => onChange(checked)}
        />
      );
    case "enum":
      return (
        <Select value={typeof value === "string" ? value : ""} onValueChange={(next) => onChange(next)}>
          <SelectTrigger id={`param-${spec.key}`} className="h-8 text-xs">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {spec.choices.map((choice) => (
              <SelectItem key={choice} value={choice} className="text-xs">
                {choice}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      );
    case "hex":
      return <HexControl spec={spec} value={value} onChange={onChange} />;
    case "colors":
      return <ColorsControl spec={spec} value={value} onChange={onChange} />;
    default:
      return null;
  }
}

function NumericControl({
  spec,
  value,
  onChange,
}: {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
}) {
  const minimum = spec.minimum ?? 0;
  const maximum = spec.maximum ?? 100;
  const step = spec.step ?? 1;
  const current = typeof value === "number" ? value : minimum;

  return (
    <div className="flex items-center gap-3">
      <Slider
        id={`param-${spec.key}`}
        value={[current]}
        min={minimum}
        max={maximum}
        step={step}
        onValueChange={([next]) => onChange(next)}
        className="flex-1"
      />
      <Input
        type="number"
        value={current}
        min={minimum}
        max={maximum}
        step={step}
        onChange={(event) => {
          const next = Number(event.target.value);
          if (Number.isFinite(next)) onChange(next);
        }}
        className="h-8 w-20 px-2 text-xs tabular-nums"
      />
    </div>
  );
}

function HexControl({
  spec,
  value,
  onChange,
}: {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
}) {
  const text = typeof value === "string" ? value : "";
  const [draft, setDraft] = useState(text);

  useEffect(() => {
    setDraft(text);
  }, [text]);

  const normalized = /^#?[0-9a-fA-F]{6}$/.test(draft.trim()) ? `#${draft.trim().replace("#", "")}` : null;

  return (
    <div className="flex items-center gap-2">
      <input
        type="color"
        value={normalized ?? "#ff00ff"}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 w-9 cursor-pointer rounded border border-border bg-transparent p-0.5"
        title="Pick a colour"
      />
      <Input
        value={draft}
        placeholder={spec.placeholder || "#ff00ff"}
        onChange={(event) => {
          setDraft(event.target.value);
          const candidate = event.target.value.trim();
          if (/^#?[0-9a-fA-F]{6}$/.test(candidate)) {
            onChange(candidate.startsWith("#") ? candidate : `#${candidate}`);
          }
        }}
        onBlur={() => {
          if (draft.trim() === "") onChange(null);
        }}
        className="h-8 flex-1 px-2 text-xs font-mono"
      />
    </div>
  );
}

function ColorsControl({
  spec,
  value,
  onChange,
}: {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
}) {
  const text = typeof value === "string" ? value : "";
  const [draft, setDraft] = useState(text);

  useEffect(() => {
    setDraft(text);
  }, [text]);

  const swatches = text
    .split(",")
    .map((part) => part.trim().replace(/^#/, ""))
    .filter((part) => /^[0-9a-fA-F]{6}$/.test(part));

  return (
    <div className="space-y-1.5">
      <Input
        value={draft}
        placeholder={spec.placeholder || "ff00ff,00ff00"}
        onChange={(event) => {
          setDraft(event.target.value);
          onChange(event.target.value.trim() === "" ? null : event.target.value);
        }}
        className="h-8 px-2 text-xs font-mono"
      />
      {swatches.length > 0 ? (
        <div className="flex flex-wrap gap-1">
          {swatches.map((swatch) => (
            <span
              key={swatch}
              className="h-3 w-3 rounded-sm border border-border"
              style={{ backgroundColor: `#${swatch}` }}
              title={`#${swatch}`}
            />
          ))}
        </div>
      ) : null}
    </div>
  );
}
