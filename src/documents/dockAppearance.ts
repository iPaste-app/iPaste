export const icons = [
  "quill", "swan", "raven", "kingfisher", "dove", "falcon", "magpie",
  "willow", "copper", "indigo", "rose", "amber", "frost",
] as const;
export type DockIcon = (typeof icons)[number];
export type Appearance = { icon: DockIcon };

export function readAppearance(raw: string | null): Appearance {
  try {
    const icon = JSON.parse(raw ?? "null")?.icon;
    if (icons.includes(icon)) return { icon };
  } catch {
    /* Ignore obsolete or damaged preferences. */
  }
  return { icon: "quill" };
}
