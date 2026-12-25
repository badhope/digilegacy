import { computed } from "vue";
import { useI18n } from "@/platform/i18n";
import zh from "../../../../content/i18n/first-day/zh-CN.json";
import en from "../../../../content/i18n/first-day/en-US.json";

const dictionaries: Record<string, Record<string, string>> = {
  "zh-CN": zh as Record<string, string>,
  "en-US": en as Record<string, string>,
};

/** First-day route copy stays in this lazy chunk, not the global entry bundle. */
export function useFirstDayI18n() {
  const { locale } = useI18n();
  const messages = computed(() => dictionaries[locale.value] ?? dictionaries["zh-CN"]);

  function tf(key: string, vars: Record<string, string | number> = {}): string {
    const template = messages.value[key] ?? (zh as Record<string, string>)[key] ?? key;
    return Object.entries(vars).reduce(
      (text, [name, value]) => text.replaceAll(`{${name}}`, String(value)),
      template,
    );
  }

  return { tf };
}