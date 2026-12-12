import { mount, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";
import { Spinner } from "nsh-perform";

function App() {
  const spinning = signal(true);
  const fast = signal(false);
  const saving = signal(false);
  const duration = () => (fast() ? 500 : 850);

  const simulateSave = () => {
    if (saving()) return;
    saving.set(true);
    setTimeout(() => saving.set(false), 1800);
  };

  return (
    <Scroll class="flex-1 bg-background text-foreground">
      <View class="gap-5 p-5">
        <View class="gap-1">
          <Text class="text-base font-semibold text-foreground">尺寸与主题语义色</Text>
          <Text class="text-xs text-muted-foreground">
            默认继承 currentColor，支持 primary / muted / destructive 与无底轨模式
          </Text>
        </View>

        <View class="flex-row flex-wrap items-center gap-6 rounded-xl border border-border bg-card p-5">
          <View class="items-center gap-2">
            <Spinner size={14} spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">14pt</Text>
          </View>
          <View class="items-center gap-2">
            <Spinner size={18} spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">18pt</Text>
          </View>
          <View class="items-center gap-2">
            <Spinner size={24} tone="primary" spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">primary</Text>
          </View>
          <View class="items-center gap-2">
            <Spinner size={24} tone="muted" spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">muted</Text>
          </View>
          <View class="items-center gap-2">
            <Spinner size={24} tone="destructive" spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">destructive</Text>
          </View>
          <View class="items-center gap-2">
            <Spinner size={28} tone="primary" track={false} spinning={spinning()} duration={duration()} decorative />
            <Text class="text-xs text-muted-foreground">no track</Text>
          </View>
        </View>

        <View class="gap-3 rounded-xl border border-border bg-card p-5">
          <Text class="text-sm font-semibold text-card-foreground">行内文字与按钮加载态</Text>
          <View class="flex-row flex-wrap items-center gap-3">
            <Spinner
              testID="demo-spinner"
              size={18}
              tone="primary"
              spinning={spinning()}
              duration={duration()}
              accessibilityLabel="正在加载"
            >
              <Text class="text-sm text-muted-foreground">正在同步会话…</Text>
            </Spinner>

            <Button
              disabled={saving()}
              onPress={simulateSave}
              class="flex-row items-center gap-2 rounded-(--radius) bg-primary px-4 py-2 text-primary-foreground hover:opacity-90 active:scale-[0.97] disabled:opacity-60"
            >
              <If when={saving()}>
                <Spinner size={14} decorative />
              </If>
              <Text class="text-xs font-semibold text-primary-foreground">
                {saving() ? "保存中…" : "模拟按钮提交"}
              </Text>
            </Button>
          </View>

          <View class="flex-row flex-wrap gap-2 pt-1">
            <Button
              onPress={() => spinning.set(!spinning())}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">
                {spinning() ? "暂停旋转" : "恢复旋转"}
              </Text>
            </Button>
            <Button
              onPress={() => fast.set(!fast())}
              class="rounded-(--radius) border border-border bg-secondary px-3 py-1.5 hover:bg-accent active:scale-[0.97]"
            >
              <Text class="text-xs font-medium text-secondary-foreground">
                {fast() ? "速度：500ms/圈" : "速度：850ms/圈"}
              </Text>
            </Button>
          </View>
        </View>
      </View>
    </Scroll>
  );
}

mount(() => (
  <Window id="main" title="Spinner">
    <App />
  </Window>
));
