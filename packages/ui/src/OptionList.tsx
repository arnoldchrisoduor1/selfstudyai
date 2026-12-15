import { type KeyboardEvent, useRef } from "react";
import { motion } from "framer-motion";

import { InlineMarkdown } from "./ContentChunk";
import { Icon } from "./Icon";
import { cn } from "./cn";
import { motionSpring } from "./motion";

export interface OptionListProps {
  options: string[];
  value: string | null;
  onChange: (value: string) => void;
  name?: string;
  /** Show 1–9 key hints for screens that bind number-key shortcuts. */
  showShortcuts?: boolean;
  className?: string;
  "data-testid"?: string;
}

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

export function OptionList({
  options,
  value,
  onChange,
  name = "options",
  showShortcuts = false,
  className,
  ...props
}: OptionListProps) {
  const refs = useRef<Array<HTMLButtonElement | null>>([]);
  const selectedIndex = options.findIndex((option) => option === value);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    const forward = event.key === "ArrowDown" || event.key === "ArrowRight";
    const backward = event.key === "ArrowUp" || event.key === "ArrowLeft";
    if (!forward && !backward) return;
    event.preventDefault();
    const from = selectedIndex >= 0 ? selectedIndex : forward ? -1 : 0;
    const next = (from + (forward ? 1 : -1) + options.length) % options.length;
    const option = options[next];
    if (option === undefined) return;
    onChange(option);
    refs.current[next]?.focus();
  }

  return (
    <div
      role="radiogroup"
      aria-label="Answer options"
      data-testid={props["data-testid"]}
      onKeyDown={onKeyDown}
      className={cn("flex flex-col gap-sm", className)}
    >
      {options.map((option, index) => {
        const selected = option === value;
        const focusable = selected || (selectedIndex < 0 && index === 0);
        return (
          <motion.button
            key={option}
            ref={(node) => {
              refs.current[index] = node;
            }}
            type="button"
            role="radio"
            aria-checked={selected}
            tabIndex={focusable ? 0 : -1}
            name={name}
            data-testid={props["data-testid"] ? `${props["data-testid"]}-option` : undefined}
            whileHover={{ x: 3 }}
            whileTap={{ scale: 0.99 }}
            transition={motionSpring}
            className={cn(
              "group relative flex min-h-14 cursor-pointer items-start gap-md rounded-card border-2 px-md py-sm text-left text-body-lg leading-snug transition-colors duration-fast",
              "focus-visible:outline-none focus-visible:shadow-focus",
              selected
                ? "border-primary bg-primary-subtle text-foreground"
                : "border-border bg-surface text-foreground hover:border-primary-border hover:bg-surface-dim",
            )}
            onClick={() => onChange(option)}
          >
            <span
              aria-hidden="true"
              className={cn(
                "mt-px inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md border text-label-md font-bold transition-colors duration-fast",
                selected
                  ? "border-primary bg-primary text-primary-foreground"
                  : "border-border bg-surface-dim text-text-muted group-hover:border-primary-border",
              )}
            >
              {selected ? <Icon name="check" size="sm" /> : (LETTERS[index] ?? index + 1)}
            </span>
            <span className="min-w-0 flex-1 self-center [overflow-wrap:anywhere]">
              <InlineMarkdown text={option} />
            </span>
            {showShortcuts && index < 9 ? (
              <kbd
                aria-hidden="true"
                className="hidden self-center rounded-sm border border-border bg-surface-dim px-xs font-mono text-label-sm text-text-subtle sm:inline-block"
              >
                {index + 1}
              </kbd>
            ) : null}
          </motion.button>
        );
      })}
    </div>
  );
}
