import { computed, mount, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import {
  type JsLiveActivityHandle,
  LiveActivityPreview,
  LiveButton,
  LiveCol,
  LiveCompactLeading,
  LiveCompactTrailing,
  LiveExpandedBottom,
  LiveExpandedLeading,
  LiveExpandedTrailing,
  LiveIsland,
  LiveLockScreen,
  LiveMinimal,
  LiveProgress,
  LiveRow,
  LiveSpacer,
  LiveSymbol,
  LiveText,
  LiveToggle,
  startLiveActivity,
} from "nsh-perform";

const ACTIVITY_KEY = "demo:recording-1";

// Detached reactive state — lives outside any page and drives the Live Activity
// directly via `startLiveActivity({ render: () => ... })`.
const running = signal(false);
const seconds = signal(18);
const level = signal(0.45);
const muted = signal(false);
const phase = signal<"recording" | "transcribing">("recording");
const lastEvent = signal("点击启动，体验脱离页面挂载的灵动岛翻译");

const elapsedText = computed(() => {
  const s = seconds();
  const mm = String(Math.floor(s / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${mm}:${ss}`;
});

const statusLabel = computed(() =>
  phase() === "recording"
    ? muted()
      ? "录音中（已静音）"
      : "正在离线录音"
    : "正在本地转写…",
);

let activeHandle: JsLiveActivityHandle | null = null;
let ticker: ReturnType<typeof setInterval> | null = null;

function stopTicker() {
  if (ticker !== null) {
    clearInterval(ticker);
    ticker = null;
  }
}

async function stopActivity(reason: string) {
  stopTicker();
  running.set(false);
  const h = activeHandle;
  activeHandle = null;
  if (h) {
    await h.end("immediate");
  }
  lastEvent.set(reason);
}

async function launchActivity() {
  if (running()) return;
  running.set(true);
  phase.set("recording");
  muted.set(false);
  seconds.set(1);
  level.set(0.35);
  lastEvent.set("Live Activity 已启动（脱离页面挂载）");

  activeHandle = await startLiveActivity({
    activityKey: ACTIVITY_KEY,
    keyline: "green",
    url: "kukac://recording/1",
    endPolicy: "immediate",
    onAction: (ev) => {
      lastEvent.set(
        `收到交互事件：${ev.actionId}${ev.on != null ? ` -> ${ev.on}` : ""}`,
      );
    },
    onError: (ev) => {
      lastEvent.set(`错误 [${ev.code}]: ${ev.message}`);
    },
    // 返回 Live Activity 组件树的方法：不挂载在任何 Page 上，
    // 内部的 signal / computed 仍然保持原生响应式更新。
    render: () => (
      <>
        <LiveLockScreen>
          <LiveRow class="gap-3 p-4 items-center">
            <LiveSymbol
              name="waveform"
              variableValue={level()}
              class="text-green-400 text-lg"
            />
            <LiveCol class="gap-0.5 items-start">
              <LiveText
                value={statusLabel()}
                class="text-sm font-semibold text-foreground"
              />
              <LiveText
                value={`已录制 ${elapsedText()} · 本地模型`}
                class="text-xs tabular-nums text-muted-foreground"
                ifStale={false}
              />
              <LiveText
                value="信号已过期，等待恢复"
                class="text-xs text-amber-400"
                ifStale={true}
              />
            </LiveCol>
            <LiveSpacer />
            <LiveToggle
              actionId="mute"
              checked={muted()}
              onChange={({ value }) => {
                muted.set(value.checked);
                lastEvent.set(value.checked ? "已在灵动岛静音" : "已在灵动岛取消静音");
              }}
            >
              <LiveText value="静音" class="text-xs text-muted-foreground" />
            </LiveToggle>
            <LiveButton
              actionId="stop"
              class="rounded-full bg-destructive px-3 py-1.5"
              onPress={() => {
                void stopActivity("已通过灵动岛按钮停止录音");
              }}
            >
              <LiveText value="停止" class="text-xs font-semibold text-white" />
            </LiveButton>
          </LiveRow>
        </LiveLockScreen>

        <LiveIsland>
          <LiveCompactLeading>
            <LiveSymbol
              name="waveform"
              variableValue={level()}
              class="text-green-400 text-sm"
            />
          </LiveCompactLeading>
          <LiveCompactTrailing>
            <LiveText
              value={elapsedText()}
              class="text-xs font-medium tabular-nums text-green-400"
              contentTransition="numericText"
            />
          </LiveCompactTrailing>
          <LiveMinimal>
            <LiveSymbol name="waveform" class="text-green-400 text-sm" />
          </LiveMinimal>
          <LiveExpandedLeading>
            <LiveRow class="gap-1.5 items-center">
              <LiveSymbol
                name="waveform"
                variableValue={level()}
                class="text-green-400 text-base"
              />
              <LiveText value={statusLabel()} class="text-xs font-semibold text-white" />
            </LiveRow>
          </LiveExpandedLeading>
          <LiveExpandedTrailing>
            <LiveText
              value={elapsedText()}
              class="text-xs font-medium tabular-nums text-green-400"
              contentTransition="numericText"
            />
          </LiveExpandedTrailing>
          <LiveExpandedBottom>
            <LiveRow class="gap-3 items-center pt-1">
              <LiveProgress value={level()} class="accent-green-400 flex-1" />
              <LiveButton
                actionId="stop"
                buttonStyle="borderedProminent"
                tint="red"
                onPress={() => {
                  void stopActivity("已通过灵动岛按钮停止录音");
                }}
              >
                <LiveText value="停止" class="text-xs font-semibold text-white" />
              </LiveButton>
            </LiveRow>
          </LiveExpandedBottom>
        </LiveIsland>
      </>
    ),
  });

  stopTicker();
  ticker = setInterval(() => {
    seconds.update((s) => s + 1);
    level.update((v) => {
      const next = v + 0.14;
      return next > 0.95 ? 0.22 : Number(next.toFixed(2));
    });
  }, 1000);
}

function App() {
  return (
    <Scroll class="flex-1 bg-background">
      <View class="mx-auto w-full max-w-[680px] gap-4 p-5">
        <View class="gap-1">
          <Text class="text-lg font-semibold text-foreground">
            Live Activity · 灵动岛组件翻译
          </Text>
          <Text class="text-xs text-muted-foreground">
            通过 startLiveActivity 传入脱离页面的响应式组件树，自动编译为 ActivityKit v2 布局与增量值更新；WASM 与桌面端自动使用内置模拟器后端预览。
          </Text>
        </View>

        {/* 交互式灵动岛模拟器（自动内嵌 LiveActivityHost） */}
        <LiveActivityPreview activityKey={ACTIVITY_KEY} mode="compact" />

        {/* 控制台 */}
        <View class="gap-3 rounded-xl border border-border bg-card p-4">
          <View class="flex-row flex-wrap gap-2">
            <Button
              onPress={() => {
                if (running()) {
                  void stopActivity("已手动结束 Live Activity");
                } else {
                  void launchActivity();
                }
              }}
              class="rounded-lg bg-primary px-3.5 py-2 active:opacity-85"
            >
              <Text class="text-xs font-medium text-primary-foreground">
                {running() ? "结束 Live Activity" : "启动 Live Activity"}
              </Text>
            </Button>

            <Button
              disabled={!running()}
              onPress={() => {
                phase.set(phase() === "recording" ? "transcribing" : "recording");
                lastEvent.set(`切换状态 -> ${statusLabel()}`);
              }}
              class="rounded-lg border border-border bg-background px-3 py-2 active:bg-muted disabled:opacity-40"
            >
              <Text class="text-xs text-foreground">切换录音 / 转写</Text>
            </Button>

            <Button
              disabled={!running()}
              onPress={() => {
                seconds.update((s) => s + 15);
                level.set(0.82);
                lastEvent.set(`增量更新 -> ${elapsedText()}`);
              }}
              class="rounded-lg border border-border bg-background px-3 py-2 active:bg-muted disabled:opacity-40"
            >
              <Text class="text-xs text-foreground">+15s 增量更新</Text>
            </Button>
          </View>

          <Text class="text-xs text-muted-foreground">{lastEvent()}</Text>
        </View>
      </View>
    </Scroll>
  );
}

mount(() => <App />);
