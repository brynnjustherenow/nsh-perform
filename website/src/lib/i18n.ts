export type Lang = "en" | "zh-CN";

/** Default language, served at the site root. */
export const DEFAULT_LANG: Lang = "en";

/** Name of each language in that language, shown by the language switcher. */
export const LANG_NAME: Record<Lang, string> = {
  en: "English",
  "zh-CN": "简体中文",
};

/** URL / content id prefix of `lang` inside the site base (`""` for the default language). */
export function langPrefix(lang: Lang): string {
  return lang === DEFAULT_LANG ? "" : `${lang.toLowerCase()}/`;
}

export function otherLang(lang: Lang): Lang {
  return lang === "en" ? "zh-CN" : "en";
}

/** Splits a docs content id (such as `zh-cn/components/spinner`) into its language and language-relative slug. */
export function splitDocId(id: string): { lang: Lang; slug: string } {
  const prefix = langPrefix("zh-CN");
  return id.startsWith(prefix)
    ? { lang: "zh-CN", slug: id.slice(prefix.length) }
    : { lang: DEFAULT_LANG, slug: id };
}

/** Renders `{token}` placeholders in translated copy as inline `<code>` elements (for `set:html`). */
export function inlineCode(text: string, className = ""): string {
  const classAttr = className ? ` class="${className}"` : "";
  return text.replace(/\{([^}]+)\}/g, `<code${classAttr}>$1</code>`);
}

export interface UiStrings {
  navComponents: string;
  navGettingStarted: string;
  githubRepo: string;
  toggleTheme: string;
  switchLang: string;
  toc: string;
  demoViewTabs: string;
  demoPreview: string;
  demoTsxSource: string;
  demoDevice: string;
  demoMobile: string;
  demoDesktop: string;
  demoViewSource: string;
  demoCopy: string;
  demoCopyTitle: string;
  demoCopied: string;
  demoOpen: string;
  demoOpenTitle: string;
  demoMissing: string;
  demoMissingEnd: string;
}

/** Chrome strings of the docs site, keyed by language. */
export const UI: Record<Lang, UiStrings> = {
  en: {
    navComponents: "Components",
    navGettingStarted: "Installation & Configuration",
    githubRepo: "GitHub repository",
    toggleTheme: "Toggle light/dark theme",
    switchLang: "Switch to 简体中文",
    toc: "On this page",
    demoViewTabs: "Switch view",
    demoPreview: "Preview",
    demoTsxSource: "TSX Source",
    demoDevice: "Device form",
    demoMobile: "Mobile",
    demoDesktop: "Desktop",
    demoViewSource: "View example source on GitHub",
    demoCopy: "Copy",
    demoCopyTitle: "Copy current source",
    demoCopied: "Copied",
    demoOpen: "Open ↗",
    demoOpenTitle: "Open the standalone WebAssembly example in a new tab",
    demoMissing: "Standalone WebAssembly example build not found; run",
    demoMissingEnd: " first.",
  },
  "zh-CN": {
    navComponents: "组件",
    navGettingStarted: "安装与配置",
    githubRepo: "GitHub 仓库",
    toggleTheme: "切换浅色/深色主题",
    switchLang: "切换到 English",
    toc: "本页目录",
    demoViewTabs: "视图切换",
    demoPreview: "预览",
    demoTsxSource: "TSX 源码",
    demoDevice: "设备形态",
    demoMobile: "手机",
    demoDesktop: "桌面",
    demoViewSource: "在 GitHub 查看示例源码",
    demoCopy: "复制",
    demoCopyTitle: "复制当前源码",
    demoCopied: "已复制",
    demoOpen: "打开 ↗",
    demoOpenTitle: "在新标签页打开独立 WebAssembly 示例",
    demoMissing: "未找到独立 WebAssembly 示例构建，请先运行",
    demoMissingEnd: "。",
  },
};
