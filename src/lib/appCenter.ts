import type { I18nKey } from "../i18n";
import { FileText, ShieldCheck, type LucideIcon } from "lucide-vue-next";

export type BuiltinAppId = "mfa-manager" | "documents";
export type AppKind = "builtin" | "user" | "marketplace";

export type AppDefinition = {
  id: BuiltinAppId;
  kind: AppKind;
  nameKey: I18nKey;
  descriptionKey: I18nKey;
  statusKey: I18nKey;
  icon: LucideIcon;
};

export const builtinApps: AppDefinition[] = [
  {
    id: "documents",
    kind: "builtin",
    nameKey: "apps.docs.name",
    descriptionKey: "apps.docs.description",
    statusKey: "appCenter.builtin",
    icon: FileText,
  },
  {
    id: "mfa-manager",
    kind: "builtin",
    nameKey: "apps.mfa.name",
    descriptionKey: "apps.mfa.description",
    statusKey: "appCenter.builtin",
    icon: ShieldCheck,
  },
];
