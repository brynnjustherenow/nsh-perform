export interface NavGroup {
  id: "start" | "feedback" | "layout";
  label: string;
}

export const NAV_GROUPS: NavGroup[] = [
  { id: "start", label: "开始使用" },
  { id: "feedback", label: "反馈与加载" },
  { id: "layout", label: "布局与列表" },
];
