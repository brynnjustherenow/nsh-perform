import { mount, platform, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";
import {
  cancelUndoToast,
  flushUndoToasts,
  type UndoProgressVariant,
  UndoToast,
  UndoToaster,
  undoToast,
} from "nsh-perform";

interface ChatItem {
  id: string;
  name: string;
  preview: string;
  time: string;
}

const INITIAL_CHATS: ChatItem[] = [
  { id: "c1", name: "产品设计评审组", preview: "24pt 同心胶囊圆角与 24pt 倒计时环居中对齐", time: "周四" },
  { id: "c2", name: "Native Shell 交流群", preview: "桌面端右下角右滑关闭，移动端底部通栏下滑关闭", time: "昨天" },
  { id: "c3", name: "离线语音识别讨论", preview: "5 秒倒计时内一键撤销，悬停或按住自动暂停", time: "12/10" },
  { id: "c4", name: "版本发布清单", preview: "onUndo 与 onCommit 严格互斥且至多触发一次", time: "12/08" },
];

function App() {
  const chats = signal<ChatItem[]>([...INITIAL_CHATS]);
  const variant = signal<UndoProgressVariant>("ring");
  const undone = signal(0);
  const committed = signal(0);
  const logs = signal<string[]>([]);
  const previewProgress = signal(0.8);
  let lastId = "";
  let seq = 0;

  const pushLog = (line: string) => {
    const t = new Date().toLocaleTimeString();
    logs.set([`[${t}] ${line}`, ...logs()].slice(0, 6));
  };

  const leaveChat = (chat: ChatItem) => {
    const prev = chats();
    const index = prev.findIndex((c) => c.id === chat.id);
    if (index < 0) return;
    chats.set(prev.filter((c) => c.id !== chat.id));
    pushLog(`待确认：退出「${chat.name}」`);

    lastId = undoToast({
      id: `leave-${chat.id}`,
      title: `您已退出「${chat.name}」。`,
      undoLabel: "撤销",
      timeout: 5000,
      onUndo: () => {
        undone.set(undone() + 1);
        const list = [...chats()];
        list.splice(Math.min(index, list.length), 0, chat);
        chats.set(list);
        pushLog(`onUndo → 已恢复「${chat.name}」`);
      },
      onCommit: () => {
        committed.set(committed() + 1);
        pushLog(`onCommit → 已彻底退出「${chat.name}」`);
      },
    });
  };

  const triggerTelegram = () => {
    seq += 1;
    const n = seq;
    lastId = undoToast({
      title: "您已退出此群组。",
      undoLabel: "撤销",
      timeout: 5000,
      onUndo: () => {
        undone.set(undone() + 1);
        pushLog(`onUndo → 撤销退出 #${n}`);
      },
      onCommit: () => {
        committed.set(committed() + 1);
        pushLog(`onCommit → 确认退出 #${n}`);
      },
    });
  };

  const triggerBurst = () => {
    for (let i = 0; i < 3; i += 1) {
      seq += 1;
      const n = seq;
      lastId = undoToast({
        title: `已将对话 #${n} 移入废纸篓。`,
        undoLabel: "撤销",
        timeout: 6000,
        onUndo: () => {
          undone.set(undone() + 1);
          pushLog(`onUndo → 恢复对话 #${n}`);
        },
        onCommit: () => {
          committed.set(committed() + 1);
          pushLog(`onCommit → 删除对话 #${n}`);
        },
      });
    }
  };

  const triggerWithClose = () => {
    seq += 1;
    const n = seq;
    lastId = undoToast({
      title: `已归档对话 #${n}`,
      description: "开启了可选关闭按钮 (closeButton: true)",
      undoLabel: "撤销",
      dismissLabel: "Dismiss",
      closeButton: true,
      timeout: 5000,
      onUndo: () => {
        undone.set(undone() + 1);
        pushLog(`onUndo → 对话 #${n}`);
      },
      onCommit: () => {
        committed.set(committed() + 1);
        pushLog(`onCommit → 对话 #${n}`);
      },
    });
  };

  return (
    <View class="flex-1 bg-background text-foreground">
      <Scroll class="flex-1">
        <View class="gap-4 p-4 pb-28">
          <View class="flex-row flex-wrap items-center justify-between gap-2">
            <Text class="text-xs font-medium text-muted-foreground">
              {`undone:${undone()} committed:${committed()}`}
            </Text>
            <Button
              onPress={() => variant.set(variant() === "ring" ? "bar" : "ring")}
              class="rounded-md border border-border bg-secondary px-2.5 py-1 hover:bg-accent"
            >
              <Text class="text-xs font-medium text-secondary-foreground">
                {variant() === "ring" ? "样式：环形倒计时（默认）" : "样式：底部进度条"}
              </Text>
            </Button>
          </View>

          <View class="overflow-hidden rounded-xl border border-border bg-card">
            <Each of={chats()} key={(c: ChatItem) => c.id}>
              {(chat, index) => (
                <View
                  class={`flex-row items-center gap-3 px-4 py-3 ${
                    index() < chats().length - 1 ? "border-b border-border" : ""
                  }`}
                >
                  <View class="size-10 flex-none items-center justify-center rounded-full bg-primary/15">
                    <Text class="text-sm font-semibold text-primary">
                      {chat().name.slice(0, 1)}
                    </Text>
                  </View>
                  <View class="flex-1 min-w-0 gap-0.5">
                    <View class="flex-row items-center justify-between gap-2">
                      <Text class="line-clamp-1 text-sm font-semibold text-card-foreground">
                        {chat().name}
                      </Text>
                      <Text class="text-xs text-muted-foreground">{chat().time}</Text>
                    </View>
                    <Text class="line-clamp-1 text-xs text-muted-foreground">
                      {chat().preview}
                    </Text>
                  </View>
                  <Button
                    onPress={() => leaveChat(chat())}
                    class="flex-none rounded-md px-2 py-1.5 hover:bg-muted active:opacity-60"
                  >
                    <Text class="text-xs font-medium text-destructive">退出</Text>
                  </Button>
                </View>
              )}
            </Each>
          </View>

          <View class="flex-row flex-wrap gap-2">
            <Button
              onPress={triggerTelegram}
              class="rounded-(--radius) bg-primary px-3 py-1.5 hover:opacity-90 active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-primary-foreground">Telegram 样式示例</Text>
            </Button>
            <Button
              onPress={triggerBurst}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">堆叠 3 条</Text>
            </Button>
            <Button
              onPress={triggerWithClose}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">带关闭按钮</Text>
            </Button>
            <Button
              onPress={() => flushUndoToasts()}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">全部提交</Text>
            </Button>
            <Button
              onPress={() => {
                if (lastId) cancelUndoToast(lastId);
              }}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">静默取消</Text>
            </Button>
            <If when={chats().length < INITIAL_CHATS.length}>
              <Button
                onPress={() => chats.set([...INITIAL_CHATS])}
                class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
              >
                <Text class="text-xs font-medium text-secondary-foreground">重置列表</Text>
              </Button>
            </If>
          </View>

          <If when={logs().length > 0}>
            <View class="gap-1 rounded-xl border border-border bg-muted p-3">
              <Text class="text-xs font-semibold text-foreground">回调日志</Text>
              <Each of={logs()} key={(line: string, i: number) => `${i}-${line}`}>
                {(line) => <Text class="text-xs text-muted-foreground">{line()}</Text>}
              </Each>
            </View>
          </If>

          <View class="gap-2.5 pt-2">
            <Text class="px-1 text-xs font-medium text-muted-foreground">
              独立 UndoToast 默认 vs 自定义覆写
            </Text>
            <UndoToast
              title="您已退出此群组。"
              undoLabel="撤销"
              progress={previewProgress()}
              remainingSeconds={Math.ceil(previewProgress() * 5)}
              onUndo={() => previewProgress.set(1.0)}
            />
            <UndoToast
              title="自定义胶囊按钮 + 底部进度条"
              description="通过 actionClass 与 progressVariant='bar' 覆写"
              undoLabel="恢复"
              dismissLabel="Dismiss preview"
              closeButton
              progressVariant="bar"
              progress={previewProgress()}
              class="rounded-xl border-primary/30"
              actionClass="rounded-full bg-primary px-3 py-1 text-primary-foreground"
              onUndo={() => previewProgress.set(1.0)}
            />
          </View>
        </View>
      </Scroll>

      <If when={!platform.desktop}>
        <View class="flex-none flex-row items-center justify-around border-t border-border bg-card px-4 py-3">
          <Text class="text-xs font-semibold text-primary">对话</Text>
          <Text class="text-xs text-muted-foreground">记录</Text>
          <Text class="text-xs text-muted-foreground">设置</Text>
        </View>
      </If>

      <UndoToaster
        progressVariant={variant()}
        bottomOffset={platform.desktop ? 16 : 64}
      />
    </View>
  );
}

mount(() => (
  <Window id="main" title="UndoToast">
    <App />
  </Window>
));
