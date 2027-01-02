import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const args = new Set(process.argv.slice(2));
const ciMode = args.has("--ci");
const updateBaseline = args.has("--update-baseline");
const rootDir = process.cwd();
const baselinePath = path.join(rootDir, "perf", "baseline.json");

function runJsonCommand(cmd, cmdArgs) {
  const res = spawnSync(cmd, cmdArgs, {
    cwd: rootDir,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (res.status !== 0) {
    process.exit(res.status ?? 1);
  }
  const lines = (res.stdout || "")
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l.startsWith("{"));
  if (lines.length === 0) {
    console.error(`No JSON output from ${cmd} ${cmdArgs.join(" ")}`);
    process.exit(1);
  }
  return JSON.parse(lines[lines.length - 1]);
}

const baseline = JSON.parse(fs.readFileSync(baselinePath, "utf8"));
const rustOut = runJsonCommand("cargo", [
  "bench",
  "-p",
  "autosplatoon-core",
  "--bench",
  "perf_guard",
  "--",
  "--json",
]);
const nodeOut = runJsonCommand(process.execPath, ["scripts/perf_frontend.mjs", "--json"]);

const measured = { ...rustOut.benchmarks, ...nodeOut.benchmarks };
const failures = [];

for (const [name, expected] of Object.entries(baseline.checksums ?? {})) {
  const actual = rustOut.checksums?.[name];
  if (actual !== expected) {
    failures.push(`checksum mismatch for ${name}: expected ${expected}, got ${actual ?? "missing"}`);
  }
}

if (updateBaseline) {
  for (const [name, entry] of Object.entries(baseline.metrics)) {
    if (typeof measured[name] === "number") {
      entry.localBaseline = measured[name];
    }
  }
  fs.writeFileSync(baselinePath, `${JSON.stringify(baseline, null, 2)}\n`, "utf8");
  console.log(`Updated localBaseline values in ${path.relative(rootDir, baselinePath)}`);
}

const tol = baseline.localTolerancePct ?? 20;
const minSlackUs = baseline.localMinSlackUs ?? 50;
const rows = [];
for (const [name, cfg] of Object.entries(baseline.metrics)) {
  const val = measured[name];
  if (typeof val !== "number") {
    failures.push(`missing benchmark metric: ${name}`);
    rows.push(`| \`${name}\` | missing | ${cfg.localBaseline} | ${cfg.ciMax} | FAIL |`);
    continue;
  }
  const localLimit =
    Math.round(Math.max(cfg.localBaseline * (1 + tol / 100), cfg.localBaseline + minSlackUs) * 10) /
    10;
  const deltaPct = (((val - cfg.localBaseline) / cfg.localBaseline) * 100).toFixed(1);
  let ok = true;
  let status = "PASS";
  if (ciMode) {
    if (val > cfg.ciMax) {
      ok = false;
      status = `FAIL (>${cfg.ciMax})`;
    }
  } else if (!updateBaseline && val > localLimit) {
    ok = false;
    status = `FAIL (>${localLimit}, +${tol}%)`;
  }
  if (!ok) {
    failures.push(`${name}: ${val} us (${status})`);
  }
  rows.push(
    `| \`${name}\` | ${val.toFixed(1)} | ${cfg.localBaseline.toFixed(1)} (${deltaPct >= 0 ? "+" : ""}${deltaPct}%) | ${cfg.ciMax} | ${status} |`,
  );
}

const header = [
  `### AutoSplatoon Performance Redline (${ciMode ? "CI" : updateBaseline ? "Update" : "Local"})`,
  "",
  "| Benchmark | Measured (us) | Local Baseline (Delta) | CI Max (us) | Status |",
  "| --- | ---: | ---: | ---: | --- |",
  ...rows,
  "",
].join("\n");

console.log(header);

if (process.env.GITHUB_STEP_SUMMARY) {
  fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${header}\n`, "utf8");
}

if (failures.length > 0) {
  console.error("Performance redline failed:");
  for (const f of failures) {
    console.error(`  - ${f}`);
  }
  process.exit(1);
}
