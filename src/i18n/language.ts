// Small windows such as the capture overlay need the user's language, not
// the main application's entire translated message catalog.
import { ref } from "vue";
import { isSupportedLanguage, type Language } from "./supported";

const STORAGE_KEY = "ipaste.language";
export const DEFAULT_LANGUAGE: Language = "en";

export function cleanLanguage(value: unknown): Language {
  return isSupportedLanguage(value) ? value : DEFAULT_LANGUAGE;
}

export const currentLanguage = ref<Language>(cleanLanguage(localStorage.getItem(STORAGE_KEY)));

export function setLanguage(language: Language, options: { persist?: boolean } = {}) {
  currentLanguage.value = cleanLanguage(language);
  if (options.persist ?? true) localStorage.setItem(STORAGE_KEY, currentLanguage.value);
  document.documentElement.lang = currentLanguage.value;
}

setLanguage(currentLanguage.value, { persist: false });
