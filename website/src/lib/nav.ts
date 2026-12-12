import type { Lang } from "./i18n";

export interface NavGroup {
  id: "start" | "live-activity" | "feedback" | "layout";
  label: Record<Lang, string>;
}

export const NAV_GROUPS: NavGroup[] = [
  { id: "start", label: { en: "Getting Started", "zh-CN": "开始使用" } },
  { id: "live-activity", label: { en: "Core · Dynamic Island", "zh-CN": "核心 · 灵动岛" } },
  { id: "feedback", label: { en: "Feedback & Loading", "zh-CN": "反馈与加载" } },
  { id: "layout", label: { en: "Layout & Lists", "zh-CN": "布局与列表" } },
];
