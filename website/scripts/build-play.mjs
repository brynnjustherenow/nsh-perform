#!/usr/bin/env node
// Packages each standalone example in `examples/<name>` into `website/public/play/<name>/`
// via `nsh package --target web`, and patches `nsh-start.*.js` so each live demo iframe
// honors `?theme=light|dark` and `?idiom=phone|desktop|pad`.

import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const websiteDir = resolve(__dirname, "..");
const repoRoot = resolve(websiteDir, "..");
const examplesRoot = join(repoRoot, "examples");
const playRoot = join(websiteDir, "public", "play");

const ALL_EXAMPLES = ["spinner", "spinner-overlay", "undo-toast", "group-card", "live-activity"];

const onlyIdx = process.argv.indexOf("--only");
const targets =
  onlyIdx >= 0 && process.argv[onlyIdx + 1]
    ? process.argv[onlyIdx + 1].split(",").map((s) => s.trim()).filter(Boolean)
    : ALL_EXAMPLES;

const nshBin = process.platform === "win32" ? "nsh.exe" : "nsh";

function patchStartScript(targetDir) {
  const startFile = readdirSync(targetDir).find(
    (name) => name.startsWith("nsh-start.") && name.endsWith(".js"),
  );
  if (!startFile) return;

  const startPath = join(targetDir, startFile);
  let js = readFileSync(startPath, "utf8");
  const marker = 'createPlayer(document.getElementById("app"), {';
  if (!js.includes(marker) || js.includes("__nshDemoParams")) return;

  const inject = `const __nshDemoParams = new URLSearchParams(location.search);
  const __nshDemoTheme = __nshDemoParams.get("theme");
  const __nshDemoIdiom = __nshDemoParams.get("idiom");
  const __nshDemoDark = __nshDemoTheme === "dark" ? true : __nshDemoTheme === "light" ? false : undefined;
  const __nshDemoIdiomOpt = (__nshDemoIdiom === "phone" || __nshDemoIdiom === "desktop" || __nshDemoIdiom === "pad") ? __nshDemoIdiom : undefined;
`;
  js = js.replace(
    'const { createPlayer } = await import(url(app.runtime));',
    `const { createPlayer } = await import(url(app.runtime));\n  ${inject}`,
  );
  js = js.replace(
    marker,
    `${marker}\n      ...(__nshDemoDark !== undefined ? { dark: __nshDemoDark } : {}),\n      ...(__nshDemoIdiomOpt !== undefined ? { idiom: __nshDemoIdiomOpt } : {}),`,
  );
  writeFileSync(startPath, js, "utf8");

  for (const ext of [".br", ".gz"]) {
    const sidecar = startPath + ext;
    if (existsSync(sidecar)) rmSync(sidecar);
  }
}

mkdirSync(playRoot, { recursive: true });

for (const name of targets) {
  const exampleDir = join(examplesRoot, name);
  const nshJsonPath = join(exampleDir, "nsh.json");
  if (!existsSync(nshJsonPath)) {
    console.error(`Example not found: ${exampleDir}`);
    process.exit(1);
  }
  const manifest = JSON.parse(readFileSync(nshJsonPath, "utf8"));
  const appDirName = manifest.name || name;

  console.log(`\n=== Packaging examples/${name} (${appDirName}) ===`);
  execFileSync(nshBin, ["package", "--target", "web"], {
    cwd: exampleDir,
    stdio: "inherit",
  });

  const packagedDir = join(exampleDir, ".nsh", "out", appDirName);
  if (!existsSync(join(packagedDir, "index.html"))) {
    console.error(`Packaged output missing at ${packagedDir}`);
    process.exit(1);
  }

  const dest = join(playRoot, name);
  rmSync(dest, { recursive: true, force: true });
  mkdirSync(dest, { recursive: true });
  cpSync(packagedDir, dest, { recursive: true });
  patchStartScript(dest);
  console.log(`Ready: ${dest}`);
}
