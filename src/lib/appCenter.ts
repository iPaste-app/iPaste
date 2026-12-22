import type { I18nKey } from "../i18n";
import authenticatorIcon from "../assets/app-center/authenticator.svg";
import lightDocsIcon from "../assets/app-center/light-docs.svg";
import screenshotIcon from "../assets/app-center/screenshot.svg";

export type BuiltinAppId = "mfa-manager" | "documents" | "capture";
export type AppKind = "builtin" | "user" | "marketplace";

export type AppDefinition = {
  id: BuiltinAppId;
  kind: AppKind;
  nameKey: I18nKey;
  descriptionKey: I18nKey;
  tagKeys: readonly I18nKey[];
  statusKey: I18nKey;
  iconSrc: string;
};

export const builtinApps: AppDefinition[] = [
  {
    id: "documents",
    kind: "builtin",
    nameKey: "apps.docs.name",
    descriptionKey: "apps.docs.description",
    tagKeys: [
      "apps.docs.tag.documents",
      "apps.docs.name",
      "apps.docs.tag.quickNotes",
      "apps.docs.tag.dockedDocs",
    ],
    statusKey: "appCenter.builtin",
    iconSrc: lightDocsIcon,
  },
  {
    id: "mfa-manager",
    kind: "builtin",
    nameKey: "apps.mfa.name",
    descriptionKey: "apps.mfa.description",
    tagKeys: [
      "apps.mfa.tag.2fa",
      "apps.mfa.tag.mfa",
      "apps.mfa.tag.twoFactor",
      "apps.mfa.tag.oneTimeCodes",
    ],
    statusKey: "appCenter.builtin",
    iconSrc: authenticatorIcon,
  },
  {
    id: "capture",
    kind: "builtin",
    nameKey: "apps.capture.name",
    descriptionKey: "apps.capture.description",
    tagKeys: ["context.annotateImage", "context.pinImage"],
    statusKey: "appCenter.builtin",
    iconSrc: screenshotIcon,
  },
];
