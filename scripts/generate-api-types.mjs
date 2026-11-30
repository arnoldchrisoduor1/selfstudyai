import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const specPath = resolve(root, "target/openapi.json");
const outPath = resolve(root, "apps/web/src/lib/api-types.ts");

const spec = execFileSync(
  "cargo",
  ["run", "-q", "-p", "api", "--bin", "export_openapi"],
  { cwd: root, encoding: "utf8" },
);
mkdirSync(dirname(specPath), { recursive: true });
writeFileSync(specPath, spec);
execFileSync(
  "npm",
  ["exec", "--", "openapi-typescript", specPath, "-o", outPath],
  { cwd: root, stdio: "inherit", shell: process.platform === "win32" },
);
