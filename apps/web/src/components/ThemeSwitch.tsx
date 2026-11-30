import { useEffect, useState } from "react";

import { Button } from "@self-study/ui/Button";
import { Icon } from "@self-study/ui/Icon";

import { applyTheme, persistTheme, readStoredTheme, type ThemeChoice } from "@/lib/theme";

export function ThemeSwitch() {
  const [theme, setTheme] = useState<ThemeChoice>("light");

  useEffect(() => {
    const sync = () => {
      setTheme(document.documentElement.classList.contains("dark") ? "dark" : "light");
    };
    sync();
    if (readStoredTheme()) return;
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => {
      if (readStoredTheme()) return;
      const next: ThemeChoice = media.matches ? "dark" : "light";
      applyTheme(next);
      setTheme(next);
    };
    media.addEventListener("change", onChange);
    return () => media.removeEventListener("change", onChange);
  }, []);

  const dark = theme === "dark";

  return (
    <Button
      type="button"
      variant="quiet"
      className="min-w-11 shrink-0 px-sm"
      aria-pressed={dark}
      aria-label={dark ? "Switch to light mode" : "Switch to dark mode"}
      title={dark ? "Light mode" : "Dark mode"}
      data-testid="header-theme"
      onClick={() => {
        const next: ThemeChoice = dark ? "light" : "dark";
        persistTheme(next);
        setTheme(next);
      }}
    >
      <Icon name={dark ? "light_mode" : "dark_mode"} />
    </Button>
  );
}
