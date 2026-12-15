import { Fragment, type MouseEvent, type ReactNode } from "react";
import { AnimatePresence, MotionConfig, motion } from "framer-motion";

import { cn } from "./cn";
import { Icon } from "./Icon";
import { fadeSlideX, motionBase, motionFast, motionSpring } from "./motion";
import { useMediaQuery } from "./useMediaQuery";

export interface SidebarItem {
  href: string;
  label: string;
  current?: boolean;
  icon?: ReactNode;
  badge?: string;
  group?: string;
}

export interface SidebarProps {
  title: string;
  items: SidebarItem[];
  className?: string;
  collapsed?: boolean;
  onToggleCollapse?: () => void;
  /** Mobile drawer visibility. Ignored at md+. */
  mobileOpen?: boolean;
  onMobileClose?: () => void;
  /** Client-side navigation hook. When set, plain left-clicks are intercepted and routed through it. */
  onNavigate?: (href: string) => void;
  id?: string;
}

const focusRing = "focus-visible:outline-none focus-visible:shadow-focus";

export function SidebarLogo({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "inline-flex h-logo w-logo shrink-0 items-center justify-center rounded-md bg-gradient-to-br from-primary to-primary-hover text-primary-foreground shadow-sm",
        className,
      )}
    >
      <Icon name="menu_book" size="sm" />
    </span>
  );
}

export function SidebarGroupLabel({ children, compact }: { children: ReactNode; compact: boolean }) {
  return compact ? (
    <motion.div
      aria-hidden="true"
      initial={{ opacity: 0, scaleX: 0.4 }}
      animate={{ opacity: 1, scaleX: 1 }}
      transition={motionBase}
      className="mx-sm my-sm h-px bg-border"
    />
  ) : (
    <motion.p
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      transition={motionBase}
      className="px-sm pb-xs pt-md text-label-sm font-semibold uppercase tracking-wide text-text-muted"
    >
      {children}
    </motion.p>
  );
}

export interface SidebarToggleProps {
  compact: boolean;
  controls: string;
  onClick: () => void;
}

/** Collapse / expand control. In compact mode it doubles as the brand mark and reveals the expand icon on hover. */
export function SidebarToggle({ compact, controls, onClick }: SidebarToggleProps) {
  const label = compact ? "Expand sidebar" : "Collapse sidebar";
  return (
    <motion.button
      type="button"
      data-testid="sidebar-toggle"
      aria-expanded={!compact}
      aria-controls={controls}
      aria-label={label}
      title={`${label} (Ctrl+B)`}
      onClick={onClick}
      whileHover={{ scale: 1.05 }}
      whileTap={{ scale: 0.92 }}
      transition={motionFast}
      className={cn(
        "group relative hidden h-11 w-11 shrink-0 cursor-pointer items-center justify-center rounded-md border border-border bg-surface-dim text-text-muted transition-colors duration-fast hover:border-primary-border hover:bg-primary-subtle hover:text-primary md:inline-flex",
        focusRing,
      )}
    >
      {compact ? (
        <>
          <SidebarLogo className="transition-opacity duration-fast group-hover:opacity-0 group-focus-visible:opacity-0" />
          <Icon
            name="keyboard_double_arrow_right"
            className="absolute opacity-0 transition-opacity duration-fast group-hover:opacity-100 group-focus-visible:opacity-100"
          />
        </>
      ) : (
        <Icon name="keyboard_double_arrow_left" />
      )}
    </motion.button>
  );
}

export interface SidebarNavItemProps {
  item: SidebarItem;
  compact: boolean;
  index: number;
  onNavigate?: (href: string) => void;
  onActivate?: () => void;
}

export function SidebarNavItem({ item, compact, index, onNavigate, onActivate }: SidebarNavItemProps) {
  function handleClick(event: MouseEvent<HTMLAnchorElement>) {
    onActivate?.();
    const modified = event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0;
    if (!onNavigate || modified) return;
    event.preventDefault();
    onNavigate(item.href);
  }

  return (
    <motion.a
      href={item.href}
      aria-current={item.current ? "page" : undefined}
      title={compact ? item.label : undefined}
      onClick={handleClick}
      initial={{ opacity: 0, x: -10 }}
      animate={{ opacity: 1, x: 0 }}
      transition={{ ...motionBase, delay: index * 0.03 }}
      whileTap={{ scale: 0.97 }}
      className={cn(
        "group relative inline-flex min-h-11 w-full cursor-pointer items-center gap-sm rounded-lg px-sm text-label-md font-semibold transition-colors duration-fast motion-reduce:transition-none",
        focusRing,
        compact && "justify-center px-0",
        item.current ? "text-primary" : "text-text-muted hover:bg-muted hover:text-foreground",
      )}
    >
      {item.current ? (
        <>
          <motion.span
            layoutId="sidebar-active-pill"
            transition={motionSpring}
            aria-hidden="true"
            className="absolute inset-0 rounded-lg bg-primary-subtle"
          />
          <motion.span
            layoutId="sidebar-active-bar"
            transition={motionSpring}
            aria-hidden="true"
            className="absolute inset-y-sm left-0 w-1 rounded-full bg-primary"
          />
        </>
      ) : null}
      {item.icon ? (
        <span
          aria-hidden="true"
          className="relative inline-flex h-8 w-8 shrink-0 items-center justify-center transition-transform duration-fast group-hover:scale-110"
        >
          {item.icon}
          {compact && item.badge ? (
            <span className="absolute right-0 top-0 h-sm w-sm rounded-full bg-primary ring-2 ring-surface" />
          ) : null}
        </span>
      ) : null}
      {compact ? (
        <span className="sr-only">{item.label}</span>
      ) : (
        <AnimatePresence initial={false}>
          <motion.span key="label" {...fadeSlideX} transition={motionFast} className="relative min-w-0 flex-1 truncate">
            {item.label}
          </motion.span>
        </AnimatePresence>
      )}
      {!compact && item.badge ? (
        <motion.span
          initial={{ scale: 0.6, opacity: 0 }}
          animate={{ scale: 1, opacity: 1 }}
          transition={motionSpring}
          className={cn(
            "relative ml-auto rounded-full px-sm font-mono text-mono-metric",
            item.current ? "bg-surface text-primary" : "bg-primary-subtle text-primary",
          )}
        >
          {item.badge}
        </motion.span>
      ) : null}
    </motion.a>
  );
}

export function Sidebar({
  title,
  items,
  className,
  collapsed = false,
  onToggleCollapse,
  mobileOpen = false,
  onMobileClose,
  onNavigate,
  id = "app-sidebar",
}: SidebarProps) {
  const isDesktop = useMediaQuery("(min-width: 768px)");
  const compact = collapsed && isDesktop;

  return (
    <MotionConfig reducedMotion="user">
      <aside
        id={id}
        data-testid="sidebar"
        data-collapsed={collapsed ? "true" : "false"}
        data-mobile-open={mobileOpen ? "true" : "false"}
        className={cn(
          "z-sidebar flex h-dvh max-h-dvh shrink-0 flex-col overflow-hidden border-r border-border bg-surface",
          "transition-[width,transform] duration-slow ease-standard motion-reduce:transition-none",
          "md:static md:translate-x-0",
          collapsed ? "md:w-sidebar-collapsed" : "md:w-sidebar",
          "fixed inset-y-0 left-0 w-sidebar",
          mobileOpen ? "translate-x-0 shadow-lg" : "-translate-x-full md:shadow-none",
          className,
        )}
      >
        <div
          className={cn(
            "flex h-header shrink-0 items-center gap-sm border-b border-border px-md",
            compact && "justify-center px-sm",
          )}
        >
          {compact ? null : (
            <>
              <SidebarLogo />
              <p className="min-w-0 flex-1 truncate text-headline-sm text-foreground">{title}</p>
            </>
          )}
          {onToggleCollapse ? (
            <SidebarToggle compact={compact} controls={id} onClick={onToggleCollapse} />
          ) : null}
          <button
            type="button"
            className={cn(
              "inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center rounded-md border border-border bg-surface-dim text-text-muted transition-colors duration-fast hover:text-primary md:hidden",
              focusRing,
            )}
            onClick={onMobileClose}
            aria-label="Close navigation"
          >
            <Icon name="close" />
          </button>
        </div>

        <nav
          aria-label={title}
          className="sidebar-scroll flex min-h-0 flex-1 flex-col gap-xs overflow-y-auto overflow-x-hidden p-sm"
        >
          {items.map((item, index) => {
            const prevGroup = index > 0 ? items[index - 1]?.group : undefined;
            const showGroup = item.group && item.group !== prevGroup;
            return (
              <Fragment key={item.href}>
                {showGroup ? <SidebarGroupLabel compact={compact}>{item.group}</SidebarGroupLabel> : null}
                <SidebarNavItem
                  item={item}
                  index={index}
                  compact={compact}
                  onNavigate={onNavigate}
                  onActivate={onMobileClose}
                />
              </Fragment>
            );
          })}
        </nav>
      </aside>
    </MotionConfig>
  );
}
