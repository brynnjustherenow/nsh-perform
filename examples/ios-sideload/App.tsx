import { computed, mount, safeAreaInsets, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import {
  type JsLiveActivityHandle,
  LiveActivityHost,
  liveActivityCapabilities,
  liveActivityPermissions,
  LiveButton,
  LiveCol,
  LiveCompactLeading,
  LiveCompactTrailing,
  LiveDivider,
  LiveExpandedBottom,
  LiveExpandedCenter,
  LiveExpandedLeading,
  LiveExpandedTrailing,
  LiveGauge,
  LiveIsland,
  LiveLink,
  LiveLockScreen,
  LiveMinimal,
  LivePath,
  LiveProgress,
  LiveRow,
  LiveSmall,
  LiveSpacer,
  LiveSymbol,
  LiveText,
  LiveTimer,
  LiveToggle,
  LiveZStack,
  startLiveActivity,
} from "nsh-perform";

type PresetId = "none" | "recording" | "delivery" | "countdown" | "themed";

const activePreset = signal<PresetId>("none");
const step = signal(1);
const progress = signal(0.35);
const muted = signal(false);
const startMs = signal(Date.now());
const endMs = signal(Date.now() + 5 * 60 * 1000);
const envStatus = signal("检测平台能力中…");
const logs = signal<string[]>(["准备就绪：点击下方按钮启动不同组件的灵动岛"]);

let currentHandle: JsLiveActivityHandle | null = null;

function appendLog(msg: string) {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  const ss = String(now.getSeconds()).padStart(2, "0");
  logs.update((prev) => [`[${hh}:${mm}:${ss}] ${msg}`, ...prev].slice(0, 8));
}

const percentText = computed(() => `${Math.round(progress() * 100)}%`);
const deliveryStage = computed(() => {
  const p = progress();
  if (p < 0.35) return "商家备餐中";
  if (p < 0.75) return "骑手配送中";
  if (p < 0.99) return "即将送达";
  return "已送达门口";
});

async function refreshDiagnostics() {
  const [caps, perms] = await Promise.all([
    liveActivityCapabilities(),
    liveActivityPermissions(),
  ]);
  envStatus.set(
    `${caps.platform} · ${caps.backend} · layout=${caps.supported ? "yes" : "no"} · actions=${caps.actions ? "yes" : "no"} · perm=${perms.liveActivities}`,
  );
}

async function endCurrent(reason?: string) {
  const h = currentHandle;
  currentHandle = null;
  activePreset.set("none");
  if (h) {
    await h.end("immediate");
    if (reason) appendLog(reason);
  }
}

async function launchPreset(preset: Exclude<PresetId, "none">) {
  await endCurrent();
  const now = Date.now();
  startMs.set(now);
  endMs.set(now + 5 * 60 * 1000);
  step.set(1);
  progress.set(0.35);
  muted.set(false);
  activePreset.set(preset);

  const commonCallbacks = {
    endPolicy: "immediate" as const,
    onStateChange: (ev: { activityKey: string; state: string; revision: number }) => {
      appendLog(`state[${ev.activityKey}] -> ${ev.state} (rev ${ev.revision})`);
    },
    onAction: (ev: { actionId: string; on?: boolean | null }) => {
      appendLog(`action -> ${ev.actionId}${ev.on != null ? `=${ev.on}` : ""}`);
    },
    onError: (ev: { code: string; message: string }) => {
      appendLog(`ERROR [${ev.code}]: ${ev.message}`);
    },
  };

  if (preset === "recording") {
    appendLog("启动：录音灵动岛（Symbol + Timer + Progress + Toggle + Button）");
    currentHandle = await startLiveActivity({
      activityKey: "island:recording",
      keyline: "green",
      url: "islanddemo://recording",
      ...commonCallbacks,
      render: () => (
        <>
          <LiveLockScreen>
            <LiveRow class="gap-3 p-4 items-center">
              <LiveSymbol
                name="waveform"
                variableValue={progress()}
                class="text-green-400 text-xl"
              />
              <LiveCol class="gap-0.5 items-start">
                <LiveText
                  value={muted() ? "录音中（已静音）" : "离线语音录音"}
                  class="text-base font-semibold text-foreground"
                />
                <LiveTimer
                  start={startMs()}
                  end={endMs()}
                  countsDown={false}
                  class="text-xs tabular-nums text-muted-foreground"
                />
              </LiveCol>
              <LiveSpacer />
              <LiveToggle
                actionId="mute"
                checked={muted()}
                onChange={({ value }) => {
                  muted.set(value.checked);
                  appendLog(value.checked ? "已静音" : "已取消静音");
                }}
              >
                <LiveText value="静音" class="text-xs" />
              </LiveToggle>
              <LiveButton
                actionId="stop"
                buttonStyle="borderedProminent"
                tint="red"
                onPress={() => {
                  void endCurrent("由灵动岛停止录音");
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
                variableValue={progress()}
                class="text-green-400 text-sm"
              />
            </LiveCompactLeading>
            <LiveCompactTrailing>
              <LiveTimer
                start={startMs()}
                end={endMs()}
                countsDown={false}
                class="text-xs font-medium tabular-nums text-green-400"
              />
            </LiveCompactTrailing>
            <LiveMinimal>
              <LiveSymbol name="waveform" class="text-green-400 text-sm" />
            </LiveMinimal>
            <LiveExpandedLeading>
              <LiveSymbol
                name="mic.fill"
                class={muted() ? "text-amber-400 text-lg" : "text-green-400 text-lg"}
              />
            </LiveExpandedLeading>
            <LiveExpandedTrailing>
              <LiveTimer
                start={startMs()}
                end={endMs()}
                countsDown={false}
                class="text-sm font-semibold tabular-nums text-green-400"
              />
            </LiveExpandedTrailing>
            <LiveExpandedCenter>
              <LiveText
                value={muted() ? "已静音" : "正在录音"}
                class="text-xs font-semibold text-white"
              />
            </LiveExpandedCenter>
            <LiveExpandedBottom>
              <LiveRow class="gap-3 items-center pt-1">
                <LiveProgress value={progress()} class="accent-green-400 flex-1" />
                <LiveButton
                  actionId="stop"
                  buttonStyle="borderedProminent"
                  tint="red"
                  onPress={() => {
                    void endCurrent("由展开灵动岛停止");
                  }}
                >
                  <LiveText value="停止" class="text-xs font-semibold text-white" />
                </LiveButton>
              </LiveRow>
            </LiveExpandedBottom>
          </LiveIsland>

          <LiveSmall>
            <LiveRow class="gap-2 items-center">
              <LiveSymbol name="waveform" class="text-green-400" />
              <LiveText value={muted() ? "静音" : "录音中"} class="text-xs font-semibold" />
            </LiveRow>
          </LiveSmall>
        </>
      ),
    });
    return;
  }

  if (preset === "delivery") {
    appendLog("启动：配送进度岛（Circular Progress + Gauge + numericText + Divider + Link）");
    currentHandle = await startLiveActivity({
      activityKey: "island:delivery",
      keyline: "blue",
      url: "islanddemo://order/42",
      ...commonCallbacks,
      render: () => (
        <>
          <LiveLockScreen>
            <LiveCol class="gap-2.5 p-4 items-start">
              <LiveRow class="gap-2 items-center w-full">
                <LiveSymbol name="shippingbox.fill" class="text-sky-400 text-lg" />
                <LiveText
                  value={`订单 #42 · ${deliveryStage()}`}
                  class="text-sm font-semibold text-foreground"
                />
                <LiveSpacer />
                <LiveText
                  value={percentText()}
                  class="text-sm font-bold tabular-nums text-sky-400"
                  contentTransition="numericText"
                />
              </LiveRow>
              <LiveProgress value={progress()} class="accent-sky-400 w-full" />
              <LiveDivider />
              <LiveRow class="gap-2 items-center w-full">
                <LiveText
                  value={`第 ${step()} 次增量更新`}
                  class="text-xs text-muted-foreground"
                />
                <LiveSpacer />
                <LiveLink url="islanddemo://order/42/map">
                  <LiveText value="查看路线 →" class="text-xs font-medium text-sky-400" />
                </LiveLink>
              </LiveRow>
            </LiveCol>
          </LiveLockScreen>

          <LiveIsland>
            <LiveCompactLeading>
              <LiveSymbol name="shippingbox.fill" class="text-sky-400 text-sm" />
            </LiveCompactLeading>
            <LiveCompactTrailing>
              <LiveText
                value={percentText()}
                class="text-xs font-semibold tabular-nums text-sky-400"
                contentTransition="numericText"
              />
            </LiveCompactTrailing>
            <LiveMinimal>
              <LiveProgress value={progress()} kind="circular" tint="cyan" />
            </LiveMinimal>
            <LiveExpandedLeading>
              <LiveSymbol name="shippingbox.fill" class="text-sky-400 text-xl" />
            </LiveExpandedLeading>
            <LiveExpandedTrailing>
              <LiveGauge value={progress()} min={0} max={1} kind="circular" tint="cyan" />
            </LiveExpandedTrailing>
            <LiveExpandedCenter>
              <LiveText value={deliveryStage()} class="text-sm font-semibold text-white" />
            </LiveExpandedCenter>
            <LiveExpandedBottom>
              <LiveProgress value={progress()} class="accent-sky-400 w-full" />
            </LiveExpandedBottom>
          </LiveIsland>
        </>
      ),
    });
    return;
  }

  if (preset === "countdown") {
    appendLog("启动：倒计时 + 自定义 SVG Path + ZStack + StandBy/Stale 岛");
    currentHandle = await startLiveActivity({
      activityKey: "island:countdown",
      keyline: "orange",
      staleAt: now + 90 * 1000,
      ...commonCallbacks,
      render: () => (
        <>
          <LiveLockScreen>
            <LiveRow class="gap-3 p-4 items-center">
              <LiveZStack class="w-9 h-9 rounded-full bg-orange-500/20">
                <LivePath
                  d="M12 2 L15 9 L22 9.5 L16.5 14 L18.2 21 L12 17.2 L5.8 21 L7.5 14 L2 9.5 L9 9 Z"
                  width={24}
                  height={24}
                  class="text-orange-400"
                />
              </LiveZStack>
              <LiveCol class="gap-0.5 items-start">
                <LiveText
                  value="专注番茄钟"
                  class="text-base font-semibold text-foreground"
                />
                <LiveText
                  value="StandBy 全屏模式已激活"
                  class="text-xs text-orange-400"
                  ifFullscreen={true}
                />
                <LiveText
                  value="计时同步正常"
                  class="text-xs text-muted-foreground"
                  ifStale={false}
                  ifFullscreen={false}
                />
                <LiveText
                  value="状态已过期（ifStale）"
                  class="text-xs text-red-400"
                  ifStale={true}
                />
              </LiveCol>
              <LiveSpacer />
              <LiveTimer
                start={startMs()}
                end={endMs()}
                countsDown={true}
                class="text-lg font-bold tabular-nums text-orange-400"
              />
            </LiveRow>
          </LiveLockScreen>

          <LiveIsland>
            <LiveCompactLeading>
              <LiveSymbol name="timer" class="text-orange-400 text-sm" />
            </LiveCompactLeading>
            <LiveCompactTrailing>
              <LiveTimer
                start={startMs()}
                end={endMs()}
                countsDown={true}
                class="text-xs font-semibold tabular-nums text-orange-400"
              />
            </LiveCompactTrailing>
            <LiveMinimal>
              <LiveSymbol name="timer" class="text-orange-400 text-sm" />
            </LiveMinimal>
            <LiveExpandedLeading>
              <LiveSymbol name="flame.fill" class="text-orange-400 text-lg" />
            </LiveExpandedLeading>
            <LiveExpandedTrailing>
              <LiveTimer
                start={startMs()}
                end={endMs()}
                countsDown={true}
                class="text-base font-bold tabular-nums text-orange-400"
              />
            </LiveExpandedTrailing>
            <LiveExpandedBottom>
              <LiveRow class="gap-2 items-center">
                <LiveText value="自定义矢量 + 自主倒计时" class="text-xs text-zinc-400" />
                <LiveSpacer />
                <LiveText value={percentText()} class="text-xs font-semibold text-orange-400" />
              </LiveRow>
            </LiveExpandedBottom>
          </LiveIsland>
        </>
      ),
    });
    return;
  }

  appendLog("启动：主题语义 Token 自适应色岛（浅/深色自动适配）");
  currentHandle = await startLiveActivity({
    activityKey: "island:themed",
    keyline: "purple",
    ...commonCallbacks,
    render: () => (
      <>
        <LiveLockScreen>
          <LiveRow class="gap-3 p-4 items-center bg-card rounded-2xl">
            <LiveSymbol name="bolt.fill" class="text-purple-400 text-xl" />
            <LiveCol class="gap-0.5 items-start">
              <LiveText
                value={`NSH 语义 Token · Step ${step()}`}
                class="text-sm font-semibold text-foreground"
                contentTransition="numericText"
              />
              <LiveText
                value="text-foreground / bg-card / text-muted-foreground 自动转 AdaptiveColor"
                class="text-xs text-muted-foreground"
                lineLimit={2}
              />
            </LiveCol>
          </LiveRow>
        </LiveLockScreen>

        <LiveIsland>
          <LiveCompactLeading>
            <LiveSymbol name="bolt.fill" class="text-purple-400 text-sm" />
          </LiveCompactLeading>
          <LiveCompactTrailing>
            <LiveText
              value={`#${step()}`}
              class="text-xs font-semibold tabular-nums text-purple-400"
              contentTransition="numericText"
            />
          </LiveCompactTrailing>
          <LiveMinimal>
            <LiveSymbol name="bolt.fill" class="text-purple-400 text-sm" />
          </LiveMinimal>
          <LiveExpandedLeading>
            <LiveSymbol name="bolt.fill" class="text-purple-400 text-lg" />
          </LiveExpandedLeading>
          <LiveExpandedTrailing>
            <LiveText
              value={`Step ${step()}`}
              class="text-xs font-semibold tabular-nums text-purple-400"
              contentTransition="numericText"
            />
          </LiveExpandedTrailing>
          <LiveExpandedBottom>
            <LiveProgress value={progress()} tint="purple" />
          </LiveExpandedBottom>
        </LiveIsland>
      </>
    ),
  });
}

function stepUpdate() {
  if (activePreset() === "none") return;
  step.update((n) => n + 1);
  progress.update((p) => {
    const next = p + 0.2;
    return next > 1.0 ? 0.15 : Number(next.toFixed(2));
  });
  appendLog(`增量更新 -> step=${step()}, progress=${percentText()}`);
}

function PresetButton(props: {
  preset: Exclude<PresetId, "none">;
  title: string;
  subtitle: string;
}) {
  const isCurrent = () => activePreset() === props.preset;
  return (
    <Button
      onPress={() => {
        void launchPreset(props.preset);
      }}
      class={`w-full rounded-xl border px-4 py-3.5 active:opacity-80 ${
        isCurrent()
          ? "border-primary bg-primary/10"
          : "border-border bg-card"
      }`}
    >
      <View class="gap-0.5">
        <Text class="text-sm font-semibold text-foreground">{props.title}</Text>
        <Text class="text-xs text-muted-foreground">{props.subtitle}</Text>
      </View>
    </Button>
  );
}

function App() {
  void refreshDiagnostics();
  const insets = safeAreaInsets();

  return (
    <View class="flex-1 bg-background">
      {/* 根部挂载一次（零像素占位，不挂载在具体页面里） */}
      <LiveActivityHost />

      <Scroll class="flex-1">
        <View
          class="gap-4 px-5"
          style={{
            paddingTop: Math.max((insets().top || 0) + 12, 20),
            paddingBottom: Math.max((insets().bottom || 0) + 24, 32),
          }}
        >
          <View class="gap-1">
            <Text class="text-xl font-bold text-foreground">
              nsh-perform · Dynamic Island
            </Text>
            <Text class="text-xs text-muted-foreground">{envStatus()}</Text>
          </View>

          <View class="gap-2.5">
            <PresetButton
              preset="recording"
              title="1. 录音灵动岛"
              subtitle="LiveSymbol(variable) + LiveTimer(正计时) + LiveProgress + LiveToggle + LiveButton"
            />
            <PresetButton
              preset="delivery"
              title="2. 配送进度灵动岛"
              subtitle="Circular LiveProgress + LiveGauge + numericText 滚动数字 + LiveDivider + LiveLink"
            />
            <PresetButton
              preset="countdown"
              title="3. 倒计时 + 矢量 Path 灵动岛"
              subtitle="LiveTimer(倒计时) + LivePath(SVG) + LiveZStack + ifStale + StandBy(ifFullscreen)"
            />
            <PresetButton
              preset="themed"
              title="4. 主题语义 Token 灵动岛"
              subtitle="nsh_core::tailwind + nsh-base 语义色自动转浅/深 AdaptiveColor"
            />
          </View>

          <View class="flex-row gap-2.5">
            <Button
              disabled={activePreset() === "none"}
              onPress={stepUpdate}
              class="flex-1 items-center justify-center rounded-xl bg-primary py-3.5 active:opacity-85 disabled:opacity-40"
            >
              <Text class="text-sm font-semibold text-primary-foreground">
                增量更新 (+20%)
              </Text>
            </Button>

            <Button
              disabled={activePreset() === "none"}
              onPress={() => {
                void endCurrent("已结束当前灵动岛");
              }}
              class="flex-1 items-center justify-center rounded-xl bg-destructive py-3.5 active:opacity-85 disabled:opacity-40"
            >
              <Text class="text-sm font-semibold text-white">结束灵动岛</Text>
            </Button>
          </View>

          <View class="gap-1.5 rounded-xl border border-border bg-card p-3.5">
            <Text class="text-xs font-semibold text-muted-foreground">
              运行日志（切到后台 / 锁屏查看真机灵动岛效果）
            </Text>
            {logs().map((line) => (
              <Text class="text-xs text-foreground">{line}</Text>
            ))}
          </View>
        </View>
      </Scroll>
    </View>
  );
}

mount(() => <App />);
