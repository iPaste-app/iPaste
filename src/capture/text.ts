import { currentLanguage } from "../i18n";

export function tr(chinese: string, english: string) {
  return currentLanguage.value.startsWith("zh") ? chinese : english;
}
