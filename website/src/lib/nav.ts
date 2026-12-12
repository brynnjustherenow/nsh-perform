export interface NavGroup {
  id: "start" | "live-activity" | "feedback" | "layout";
  label: string;
}

export const NAV_GROUPS: NavGroup[] = [
  { id: "start", label: "开始使用" },
  { id: "live-activity", label: "核心 · 灵动岛" },
  { id: "feedback", label: "反馈与加载" },
  { id: "layout", label: "布局与列表" },
];
