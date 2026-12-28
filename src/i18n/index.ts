import { computed } from "vue";
import { catalogs, getCatalog, type Language } from "./catalogs";
import { currentLanguage, setLanguage } from "./language";
import type { I18nKey } from "./locales/en";

export type { I18nKey } from "./locales/en";

export { cleanLanguage, currentLanguage, DEFAULT_LANGUAGE, setLanguage } from "./language";

export const languageOptions = (Object.keys(catalogs) as Language[]).map((value) => ({
  value,
  label: catalogs[value].label,
  lang: value,
}));

export const currentLocale = computed(() => getCatalog(currentLanguage.value).locale ?? currentLanguage.value);

export function t(key: I18nKey, params: Record<string, string | number> = {}) {
  const template = getCatalog(currentLanguage.value).messages[key] ?? catalogs.en.messages[key] ?? key;
  return template.replace(/\{(\w+)\}/g, (placeholder, name) =>
    Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : placeholder,
  );
}

export function useI18n() {
  return {
    language: currentLanguage,
    locale: currentLocale,
    t,
    setLanguage,
  };
}
