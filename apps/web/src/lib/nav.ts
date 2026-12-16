export interface NavItem {
  href: string;
  label: string;
  /** Sidebar section heading (Learn, Practice, …). Omitted for top-level items. */
  group?: string;
}

export const basePath = process.env.NEXT_PUBLIC_BASE_PATH || "";

export const navItems: NavItem[] = [
  { href: `${basePath}/overview/`, label: "Home" },
  { href: `${basePath}/subjects/`, label: "Subjects" },
  { href: `${basePath}/tutor/`, label: "Tutor", group: "Learn" },
  { href: `${basePath}/journal/`, label: "Journal", group: "Learn" },
  { href: `${basePath}/ideas/`, label: "Ideas", group: "Learn" },
  { href: `${basePath}/saved/`, label: "Saved", group: "Practice" },
  { href: `${basePath}/quizzes/`, label: "Quizzes", group: "Practice" },
  { href: `${basePath}/study/`, label: "Reviews", group: "Practice" },
  { href: `${basePath}/tests/`, label: "Final tests", group: "Assess" },
  { href: `${basePath}/analytics/`, label: "Analytics", group: "Progress" },
  { href: `${basePath}/settings/`, label: "Settings" },
];