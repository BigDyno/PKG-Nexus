import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";

const read = (file) =>
  readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim();
const metadata = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--locked",
      "--filter-platform",
      "x86_64-pc-windows-gnu",
    ],
    { maxBuffer: 32 * 1024 * 1024 },
  ),
);
const groups = new Map();
function record(label, file) {
  const contents = read(file);
  const names = groups.get(contents) ?? new Set();
  names.add(label);
  groups.set(contents, names);
}
function collect(dir, label) {
  let found = false;
  for (const f of readdirSync(dir)) {
    if (!/^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f)) continue;
    const file = join(dir, f);
    if (statSync(file).isFile()) {
      record(label, file);
      found = true;
    } else {
      for (const name of readdirSync(file)) {
        const item = join(file, name);
        if (statSync(item).isFile()) {
          record(label, item);
          found = true;
        }
      }
    }
  }
  return found;
}
for (const {
  name,
  version,
  manifest_path,
  license,
  source,
} of metadata.packages) {
  if (!source) continue;
  const label =
    name +
    " " +
    version +
    " (" +
    license +
    ") https://crates.io/crates/" +
    name +
    "/" +
    version;
  if (collect(dirname(manifest_path), label)) continue;
  if (name.startsWith("webview2-com"))
    record(label, "licenses/webview2-rs-MIT.txt");
  else if (name === "alloc-stdlib")
    record(label, "licenses/alloc-stdlib-BSD.txt");
  else if (name === "selectors" && license === "MPL-2.0") {
    const css = metadata.packages.find((p) => p.name === "cssparser");
    record(label, join(dirname(css.manifest_path), "LICENSE"));
  } else throw Error("Missing license for " + label);
}
for (const name of [
  "react",
  "react-dom",
  "scheduler",
  "@tauri-apps/api",
  "vite",
]) {
  const dir = join("node_modules", name);
  const pkg = JSON.parse(read(join(dir, "package.json")));
  if (!collect(dir, name + " " + pkg.version + " (" + pkg.license + ")"))
    throw Error("Missing license for " + name);
}
let output =
  "PKG Nexus — dependency notices including build and test dependencies\n\n";
for (const [body, names] of groups) {
  output +=
    [...names].join("\n") + "\n\n" + body + "\n\n" + "=".repeat(80) + "\n\n";
}
writeFileSync(process.argv[2], output);
