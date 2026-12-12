import { mount, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";
import { SpinnerOverlay } from "nsh-perform";

function App() {
  const loading = signal(true);
  const dim = signal(true);
  const blockInput = signal(true);
  const clicks = signal(0);

  const reload = () => {
    loading.set(true);
    setTimeout(() => loading.set(false), 1800);
  };

  return (
    <Scroll class="flex-1 bg-background text-foreground">
      <View class="gap-5 p-5">
        <View class="gap-1">
          <Text class="text-base font-semibold text-foreground">区域加载遮罩</Text>
          <Text class="text-xs text-muted-foreground">
            包裹任意内容区块，加载时居中展示 Spinner 与说明文案，自动柔化内容并拦截重复点击
          </Text>
        </View>

        <View class="flex-row flex-wrap gap-2">
          <Button
            onPress={() => loading.set(!loading())}
            class="rounded-(--radius) bg-primary px-3.5 py-1.5 hover:opacity-90 active:scale-[0.97]"
          >
            <Text class="text-xs font-medium text-primary-foreground">
              {loading() ? "结束加载" : "开启加载"}
            </Text>
          </Button>
          <Button
            onPress={reload}
            class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
          >
            <Text class="text-xs font-medium text-secondary-foreground">模拟刷新 1.8s</Text>
          </Button>
          <Button
            onPress={() => dim.set(!dim())}
            class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
          >
            <Text class="text-xs text-secondary-foreground">
              {dim() ? "内容柔化：开" : "内容柔化：关"}
            </Text>
          </Button>
          <Button
            onPress={() => blockInput.set(!blockInput())}
            class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
          >
            <Text class="text-xs text-secondary-foreground">
              {blockInput() ? "阻断点击：开" : "阻断点击：关"}
            </Text>
          </Button>
        </View>

        <SpinnerOverlay
          testID="demo-overlay"
          loading={loading()}
          dim={dim()}
          blockInput={blockInput()}
          label="正在加载转写记录…"
          class="overflow-hidden rounded-xl border border-border bg-card"
        >
          <View class="gap-4 p-5">
            <View class="flex-row items-center justify-between gap-3">
              <View class="flex-1 min-w-0 gap-0.5">
                <Text class="text-sm font-semibold text-card-foreground">
                  Q4 产品设计评审会议
                </Text>
                <Text class="text-xs text-muted-foreground">
                  时长 42:18 · 5 位发言人 · 本地语音识别
                </Text>
              </View>
              <Button
                onPress={() => clicks.set(clicks() + 1)}
                class="rounded-md border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
              >
                <Text class="text-xs font-medium text-secondary-foreground">
                  {`卡片内点击 (${clicks()})`}
                </Text>
              </Button>
            </View>

            <View class="gap-2 rounded-lg bg-muted p-3.5">
              <Text class="text-xs text-foreground">
                发言人 1：独立 nshm 组件库提供 SpinnerOverlay，直接包裹任意 View 内容区。
              </Text>
              <Text class="text-xs text-muted-foreground">
                发言人 2：加载态结束时遮罩立即卸载，空闲状态零动画与定时开销。
              </Text>
            </View>
          </View>
        </SpinnerOverlay>
      </View>
    </Scroll>
  );
}

mount(() => (
  <Window id="main" title="SpinnerOverlay">
    <App />
  </Window>
));
