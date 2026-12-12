import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createHighlighter, type Highlighter } from "shiki";

let cachedHighlighter: Promise<Highlighter> | undefined;

async function getHighlighter(): Promise<Highlighter> {
  cachedHighlighter ??= createHighlighter({
    themes: ["github-light", "github-dark"],
    langs: ["tsx", "rust", "sh", "toml"],
  });
  return cachedHighlighter;
}

export async function highlightCode(code: string, lang: "tsx" | "rust" | "sh" | "toml"): Promise<string> {
  const highlighter = await getHighlighter();
  const html = highlighter.codeToHtml(code.trimEnd(), {
    lang,
    themes: { light: "github-light", dark: "github-dark" },
    defaultColor: false,
  });
  return html.replace('<pre class="shiki', '<pre class="astro-code shiki');
}

export function readExampleSource(name: string): string | null {
  const filePath = resolve(process.cwd(), "..", "examples", name, "App.tsx");
  if (!existsSync(filePath)) return null;
  return readFileSync(filePath, "utf8").trimEnd();
}

export function hasPackagedDemo(name: string): boolean {
  return existsSync(resolve(process.cwd(), "public", "play", name, "index.html"));
}

export function hasPublicMedia(filename: string): boolean {
  return existsSync(resolve(process.cwd(), "public", "media", filename));
}
