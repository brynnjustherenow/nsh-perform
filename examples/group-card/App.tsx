import { mount, Scroll, signal, Text, View } from "nsh";
import { Button, Switch } from "nsh/base";
import { Window } from "nsh/desktop";
import { GroupCard, GroupCardRow } from "nsh-perform";

interface HistoryEntry {
  id: string;
  title: string;
  time: string;
  duration: string;
}

const INITIAL_HISTORY: HistoryEntry[] = [
  { id: "h1", title: "周会同步 · 产品与研发", time: "今天 14:20 · 38 条", duration: "18:42" },
  { id: "h2", title: "客户端交互评审", time: "今天 10:05 · 64 条", duration: "34:15" },
  { id: "h3", title: "离线 ASR 性能复盘", time: "今天 09:00 · 21 条", duration: "11:08" },
];

function BadgeIcon(props: { letter: string; class: string }) {
  return (
    <View class={`size-7 items-center justify-center rounded-md ${props.class}`}>
      <Text class="text-xs font-semibold text-primary-foreground">{props.letter}</Text>
    </View>
  );
}

function ToggleSwitch(props: { checked: boolean; onChange: (checked: boolean) => void; label: string }) {
  return (
    <Switch
      checked={props.checked}
      onChange={({ checked }) => props.onChange(checked)}
      accessibilityLabel={props.label}
      trackClass="h-6 w-11 rounded-full bg-muted p-0.5 checked:bg-primary"
      thumbClass="size-5 rounded-full bg-background shadow-sm checked:translate-x-5 transition-transform duration-150"
    />
  );
}

function App() {
  const language = signal<"zh" | "en" | "ja">("zh");
  const vad = signal(true);
  const diarize = signal(false);
  const lastAction = signal("点击任意带箭头或单选行体验交互");
  const records = signal<HistoryEntry[]>([...INITIAL_HISTORY]);
  let addCount = 0;

  const langText = () =>
    language() === "zh" ? "简体中文" : language() === "en" ? "English" : "日本語";

  const addRecord = () => {
    addCount += 1;
    records.set([
      {
        id: `h-new-${addCount}`,
        title: `新录制会议 #${addCount}`,
        time: "刚刚 · 12 条",
        duration: "04:30",
      },
      ...records(),
    ]);
  };

  return (
    <Scroll class="flex-1 bg-background text-foreground">
      <View class="gap-6 p-5 pb-12">
        <Text class="text-xs text-muted-foreground">{`状态：${lastAction()}`}</Text>

        <GroupCard
          title="识别与常规设置"
          footer="dividerInset={56} 自动对齐图标后正文，最后一行自动不画分隔线。"
          dividerInset={56}
        >
          <GroupCardRow
            leading={<BadgeIcon letter="语" class="bg-primary" />}
            title="界面语言"
            value={langText()}
            chevron
            onPress={() => lastAction.set(`打开语言设置（当前：${langText()}）`)}
          />
          <GroupCardRow
            leading={<BadgeIcon letter="V" class="bg-foreground" />}
            title="语音活动检测 (VAD)"
            subtitle="自动跳过静音片段，降低离线推理功耗"
            trailing={
              <ToggleSwitch
                checked={vad()}
                onChange={(v) => {
                  vad.set(v);
                  lastAction.set(`VAD → ${v ? "已开启" : "已关闭"}`);
                }}
                label="语音活动检测"
              />
            }
          />
          <GroupCardRow
            leading={<BadgeIcon letter="分" class="bg-muted-foreground" />}
            title="说话人分离"
            subtitle="按声纹区分不同发言人"
            trailing={
              <ToggleSwitch
                checked={diarize()}
                onChange={(v) => {
                  diarize.set(v);
                  lastAction.set(`说话人分离 → ${v ? "已开启" : "已关闭"}`);
                }}
                label="说话人分离"
              />
            }
          />
        </GroupCard>

        <GroupCard title="单选分组（自动读屏 selected + 勾选标记）">
          <GroupCardRow
            title="简体中文"
            selected={language() === "zh"}
            onPress={() => {
              language.set("zh");
              lastAction.set("语言切换为 简体中文");
            }}
          />
          <GroupCardRow
            title="English"
            selected={language() === "en"}
            onPress={() => {
              language.set("en");
              lastAction.set("语言切换为 English");
            }}
          />
          <GroupCardRow
            title="日本語"
            selected={language() === "ja"}
            onPress={() => {
              language.set("ja");
              lastAction.set("语言切换为 日本語");
            }}
          />
        </GroupCard>

        <GroupCard
          header={
            <View class="flex-row items-center justify-between px-1">
              <Text class="text-xs font-medium text-muted-foreground">
                今天（动态列表，无需手传 isLast）
              </Text>
              <Button
                onPress={addRecord}
                class="rounded-md px-2 py-0.5 hover:bg-muted active:opacity-70"
              >
                <Text class="text-xs font-medium text-primary">+ 新增一条</Text>
              </Button>
            </View>
          }
        >
          <Each of={records()} key={(item: HistoryEntry) => item.id}>
            {(item) => (
              <GroupCardRow
                title={item().title}
                subtitle={item().time}
                value={item().duration}
                chevron
                onPress={() => lastAction.set(`打开记录：${item().title}`)}
              />
            )}
          </Each>
        </GroupCard>

        <GroupCard title="危险操作">
          <GroupCardRow
            title="清空本地缓存模型"
            destructive
            pressable
            onPress={() => lastAction.set("触发清空缓存操作")}
          />
        </GroupCard>
      </View>
    </Scroll>
  );
}

mount(() => (
  <Window id="main" title="GroupCard">
    <App />
  </Window>
));
