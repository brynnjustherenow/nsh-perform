import { open, test } from "nsh/test";

test("detached TSX startLiveActivity renders in LiveActivityPreview and handles actions", async () => {
  const app = await open("./App.tsx");
  await app.waitFor("启动 Live Activity");

  // Start detached Live Activity (never mounted on a page).
  await app.press("启动 Live Activity");
  await app.waitFor("00:01");

  // Incremental signal update updates Compact trailing without rebuilding layout.
  await app.press("+15s 增量更新");
  await app.waitFor("00:16");

  // Switch to Lock Screen presentation and toggle Mute / Stop directly in the simulator.
  await app.press("Lock Screen");
  await app.waitFor("正在离线录音");
  await app.press("静音");
  await app.waitFor("录音中（已静音）");

  await app.press("停止");
  await app.waitFor("已通过灵动岛按钮停止录音");
  await app.waitFor("No active Live Activity");
});
