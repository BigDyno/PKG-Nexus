// Flat inventory of locked inputs across targets, the static loader and shipped EXE.
// No registry requests, absolute paths or host metadata.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
const read = (path) => readFileSync(path, "utf8");
const digest = (path) => ({
  alg: "SHA-256",
  content: createHash("sha256").update(readFileSync(path)).digest("hex"),
});
const npm = JSON.parse(read("package-lock.json"));
const parts = new Map();
function add(name, version, purl, hash, license) {
  if (!name || !version || !purl) throw Error("Incomplete component");
  const entry = { type: "library", name, version, purl, "bom-ref": purl };
  if (hash) entry.hashes = [hash];
  if (license) entry.licenses = [{ license: { name: license } }];
  if (
    parts.has(purl) &&
    JSON.stringify(parts.get(purl)) !== JSON.stringify(entry)
  )
    throw Error(purl);
  parts.set(purl, entry);
}
for (const section of read("Cargo.lock").split("[[package]]").slice(1)) {
  // Cargo lock v4 registry package records have simple quoted scalar fields.
  const { name, version, checksum, source } = Object.fromEntries(
    [...section.matchAll(/^(\w+) = "([^"]+)"\r?$/gm)].map((m) => m.slice(1)),
  );
  if (!source && version !== npm.version)
    throw Error("Workspace version mismatch");
  if (!source && name === "pkg-nexus") continue;
  if (
    source &&
    (!source.startsWith("registry+") || !/^[a-f0-9]{64}$/.test(checksum))
  )
    throw Error(name);
  add(
    name,
    version,
    "pkg:cargo/" + name + "@" + encodeURIComponent(version),
    checksum && { alg: "SHA-256", content: checksum },
    source ? null : "MIT",
  );
}
for (const [path, p] of Object.entries(npm.packages)) {
  if (!path) continue;
  const name = p.name ?? path.split("node_modules/").at(-1);
  if (!p.integrity.startsWith("sha512-")) throw Error(name);
  const content = Buffer.from(p.integrity.slice(7), "base64").toString("hex");
  if (content.length !== 128) throw Error(name);
  add(
    name,
    p.version,
    "pkg:npm/" + name.replace("@", "%40") + "@" + p.version,
    { alg: "SHA-512", content },
    p.license,
  );
}
add(
  "WebView2LoaderStatic.lib",
  "1.0.3800.47",
  "pkg:generic/WebView2LoaderStatic.lib@1.0.3800.47?arch=x64",
  digest(process.argv[4]),
  "Microsoft.Web.WebView2 SDK (see WebView2-LICENSE.txt)",
);
const component = {
  type: "application",
  name: "PKG Nexus",
  version: npm.version,
  "bom-ref": "pkg-nexus",
  licenses: [{ license: { id: "MIT" } }],
  hashes: [digest(process.argv[3])],
};
const bom = {
  bomFormat: "CycloneDX",
  specVersion: "1.5",
  version: 1,
  metadata: { component },
  components: [...parts.values()],
};
writeFileSync(process.argv[2], JSON.stringify(bom, null, 2) + "\n");
console.log(parts.size, "components plus application");
