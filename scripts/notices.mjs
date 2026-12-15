import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";

const read = (file) =>
  readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim();
// The packaging script supplies locked MSVC metadata. Verify inputs before compilation.
const metadata = JSON.parse(read(process.argv[3]));
const sys = metadata.packages.filter((p) => p.name === "webview2-com-sys");
if (
  sys.length !== 1 ||
  sys[0].version !== "0.39.1" ||
  !sys[0].source?.startsWith("registry+")
)
  throw Error("Review WebView2 SDK provenance");
const loader = join(
  dirname(sys[0].manifest_path),
  "x64",
  "WebView2LoaderStatic.lib",
);
for (const [file, sha] of [
  [loader, "89c6b872783b8f6c3cedbff618adb42082d455c615453ae10cfc753f1e8f25d8"],
  [
    "licenses/WebView2-LICENSE.txt",
    "0af8f1b807512aae39c2ac1aa4d0cae65cabecb6fd554b8439a5162a0d6eca55",
  ],
  [
    "licenses/WebView2-NOTICE.txt",
    "106423785c5b7eba0a8e61d1837f2132e9c828e20ad530f565d981c1df60dd90",
  ],
]) {
  if (createHash("sha256").update(readFileSync(file)).digest("hex") !== sha)
    throw Error("WebView2 SDK file mismatch");
}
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
console.log(loader);
