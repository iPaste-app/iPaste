import type { I18nKey } from "../i18n";
import authenticatorIcon from "../assets/app-center/authenticator.webp";
import lightDocsIcon from "../assets/app-center/light-docs.webp";

export type BuiltinAppId = "mfa-manager" | "documents";
export type AppKind = "builtin" | "user" | "marketplace";

export type AppDefinition = {
  id: BuiltinAppId;
  kind: AppKind;
  nameKey: I18nKey;
  descriptionKey: I18nKey;
  statusKey: I18nKey;
  iconSrc: string;
};

export const builtinApps: AppDefinition[] = [
  {
    id: "documents",
    kind: "builtin",
    nameKey: "apps.docs.name",
    descriptionKey: "apps.docs.description",
    statusKey: "appCenter.builtin",
    iconSrc: lightDocsIcon,
  },
  {
    id: "mfa-manager",
    kind: "builtin",
    nameKey: "apps.mfa.name",
    descriptionKey: "apps.mfa.description",
    statusKey: "appCenter.builtin",
    iconSrc: authenticatorIcon,
  },
];
