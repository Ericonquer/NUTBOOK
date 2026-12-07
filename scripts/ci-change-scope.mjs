import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";

const projectRoot = fileURLToPath(new URL("../", import.meta.url));
const docs = /^(?:README(?:-CN)?\.md|docs\/(?:guides\/)?[^/]+\.md)$/;

const frontendPaths = {
  discovery: ["dist/tag-discovery.css", "dist/tag-discovery.js", "scripts/test-tag-discovery.mjs"],
  tags: ["dist/tag-management.css", "dist/tag-management.js", "scripts/test-tag-management.mjs"],
  formatting: ["dist/markdown-formatting.css", "scripts/test-markdown-formatting.mjs"],
};

export const frontendTests = {
  discovery: "scripts/test-tag-discovery.mjs",
  tags: "scripts/test-tag-management.mjs",
  formatting: "scripts/test-markdown-formatting.mjs",
};

export function classifyChanges(paths) {
  if (!paths?.length) return { scope: "full", groups: [], reason: "No reliable change list" };
  const groups = new Set();
  for (const path of paths) {
    if (docs.test(path)) continue;
    const group = Object.keys(frontendPaths).find((key) => frontendPaths[key].includes(path));
    if (!group) return { scope: "full", groups: [], reason: "Changes outside isolated frontend or documentation paths" };
    groups.add(group);
  }
  return groups.size
    ? { scope: "frontend", groups: [...groups].sort(), reason: "Isolated frontend changes" }
    : { scope: "docs", groups: [], reason: "Documentation only" };
}

// Disable rename detection so moving a shared file into an allowed path still
// records its original path. NUL separation preserves unusual filenames.
function diffPaths(args, cwd) {
  try {
    const output = execFileSync("git", ["diff", "--name-only", "--no-renames", "-z", ...args, "--"], {
      cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
    });
    return output.split("\0").filter(Boolean);
  } catch {
    return null;
  }
}

export function changedPaths(base, head, cwd = projectRoot) {
  return base && head ? diffPaths([`${base}...${head}`], cwd) : null;
}

export function localChangedPaths(cwd = projectRoot) {
  return diffPaths(["--merge-base", "origin/main"], cwd);
}

export function localPushChecks(paths) {
  const frontend = paths == null || paths.some((path) =>
    /^(?:dist\/|src\/|scripts\/|package(?:-lock)?\.json$|vite\.config\.)/.test(path) && !docs.test(path));
  return { frontend, i18n: paths == null || paths.some((path) => /^dist\/i18n(?:[./-]|$)/.test(path)) };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const paths = changedPaths(process.env.BASE_SHA, process.env.HEAD_SHA);
  const { scope, groups, reason } = classifyChanges(paths);
  console.log(`CI scope: ${scope} (${reason})${groups.length ? ` — ${groups.join(", ")}` : ""}`);
  if (scope === "docs") {
    execFileSync("git", ["diff", "--check", `${process.env.BASE_SHA}...${process.env.HEAD_SHA}`, "--"], {
      cwd: projectRoot, stdio: "inherit",
    });
  }
  if (process.env.GITHUB_OUTPUT) {
    appendFileSync(process.env.GITHUB_OUTPUT, `scope=${scope}\ngroups=${groups.join(",")}\n`);
  }
  if (process.env.GITHUB_STEP_SUMMARY) {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `CI scope: **${scope}** — ${reason}${groups.length ? ` (${groups.join(", ")})` : ""}\n`);
  }
}
