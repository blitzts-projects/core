//! Static CLDR-lite plural rule selector for native TS programs.
//!
//! `Intl.PluralRules` has no scriptc lowering; the native codemod rewrites
//! `Intl.PluralRules` to this pure-TS class so ICU-lite message formatting
//! stays fully statically compiled.

export type PluralCategory = "zero" | "one" | "two" | "few" | "many" | "other";

export class BlitzPluralRules {
  private readonly lang: string;

  constructor(locale?: string | string[]) {
    const raw = Array.isArray(locale) ? locale[0] : locale;
    this.lang = (raw ?? "en").toLowerCase().replace("_", "-").split("-")[0] ?? "en";
  }

  select(n: number): PluralCategory {
    const lang = this.lang;
    const abs = Math.abs(n);
    const mod10 = abs % 10;
    const mod100 = abs % 100;

    if (lang === "zh" || lang === "ja" || lang === "ko" || lang === "th" ||
        lang === "vi" || lang === "id" || lang === "ms" || lang === "lo" ||
        lang === "my" || lang === "km" || lang === "yue") {
      return "other";
    }
    if (lang === "ar") {
      if (n === 0) return "zero";
      if (n === 1) return "one";
      if (n === 2) return "two";
      if (mod100 >= 3 && mod100 <= 10) return "few";
      if (mod100 >= 11 && mod100 <= 99) return "many";
      return "other";
    }
    if (lang === "fr" || lang === "pt" || lang === "tr" || lang === "ca" || lang === "it") {
      if (lang === "it" && abs < 2) return "one";
      if (lang !== "it" && abs < 2) return "one";
      return "other";
    }
    if (lang === "ru" || lang === "uk" || lang === "be" || lang === "pl" ||
        lang === "cs" || lang === "sk" || lang === "hr" || lang === "sr" || lang === "bs") {
      if (mod10 === 1 && mod100 !== 11) return "one";
      if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return "few";
      if (mod10 === 0 || (mod10 >= 5 && mod10 <= 9) || (mod100 >= 11 && mod100 <= 14)) return "many";
      return "other";
    }
    if (lang === "sl") {
      if (mod100 === 1) return "one";
      if (mod100 === 2) return "two";
      if (mod100 === 3 || mod100 === 4) return "few";
      return "other";
    }
    if (lang === "lt") {
      if (mod10 === 1 && mod100 !== 11) return "one";
      if (mod10 >= 2 && (mod100 < 12 || mod100 > 14)) return "few";
      return "other";
    }
    if (lang === "lv") {
      if (n === 0) return "zero";
      if (mod10 === 1 && mod100 !== 11) return "one";
      return "other";
    }
    return n === 1 ? "one" : "other";
  }

  resolvedOptions(): { locale: string; pluralCategories: PluralCategory[] } {
    return { locale: this.lang, pluralCategories: ["zero", "one", "two", "few", "many", "other"] };
  }
}
