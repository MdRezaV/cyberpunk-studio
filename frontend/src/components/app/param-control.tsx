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

/** The engine choices are keys; the studio shows them as words. */
const CHOICE_LABELS: Record<string, string> = {
  none: "None",
  floydsteinberg: "Floyd-Steinberg",
  ordered: "Ordered",
  smart_most_used: "Smart, most used",
  most_used: "Most used",
  auto: "Auto",
  median: "Median",
  octree: "Octree",
  vertical: "Vertical",
  horizontal: "Horizontal",
  bright: "Bright",
  dark: "Dark",
  all: "All",
};

function choiceLabel(choice: string): string {
  return CHOICE_LABELS[choice] ?? choice;
}

interface ParamControlProps {
  spec: ParamSpec;
  value: ParamValue;
  onChange: (value: ParamValue) => void;
  onReset: () => void;
}

export function ParamControl({ spec, value, onChange, onReset }: ParamControlProps) {
  const isModified = value !== spec.default;

  return (
    <div className="py-2">
      <div className="flex items-center justify-between gap-2">
        <Label
          htmlFor={`param-${spec.key}`}
          className="truncate text-xs font-normal text-muted-foreground"
          title={spec.description}
        >
          {spec.label}
          {spec.unit ? (
            <span className="ml-1 text-muted-foreground/70">{spec.unit}</span>
          ) : null}
        </Label>
        {isModified ? (
          <Button
            variant="ghost"
            size="icon"
            className="size-6 shrink-0 text-muted-foreground hover:text-foreground"
            onClick={onReset}
            title={`Reset ${spec.label}`}
          >
            <RotateCcw className="size-4" />
          </Button>
        ) : null}
      </div>

      <div className="mt-1.5">
        <ControlBody spec={spec} value={value} onChange={onChange} />
      </div>
    </div>
  );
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
                {choiceLabel(choice)}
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
        title="Pick a color"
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
