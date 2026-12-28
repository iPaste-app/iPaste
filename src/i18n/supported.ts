// The full catalog is checked against this union at build time. Importing the
// registry itself needs neither the dictionaries nor a browser environment.
const languages = [
  "en", "zh-CN", "zh-TW", "ja", "ko", "es", "fr", "de", "pt-BR", "it", "ru", "pl", "tr", "nl", "id", "vi", "th",
] as const;

export type Language = typeof languages[number];
const supported = new Set<string>(languages);

export function isSupportedLanguage(value: unknown): value is Language {
  return typeof value === "string" && supported.has(value);
}
