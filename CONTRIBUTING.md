# Contributing to PKG Nexus

Start with a small reproducible example. For suspected security issues follow [the disclosure policy](SECURITY.md) before sharing details.

1. Read [Architecture](docs/architecture/ARCHITECTURE.md) and [Testing](docs/development/TESTING.md). Keep Rust engine code independent of the desktop and preserve the trusted-LAN boundary, read-only handles and explicit authorization.
2. Use synthetic packages and original artwork. Do not submit credentials, captures of personal networks, real package files, device payloads, private references or generated output. Physical installations require the operator's explicit authorization.
3. Keep changes focused. Include regression tests for changed behavior and loopback receiver tests for protocol changes. Keep receiver progress distinct from HTTP bytes and installed state.
4. Follow the [build instructions](README.md). Run the frontend build before Rust workspace checks and run the commands in docs/development/TESTING.md. Keep both lockfiles current. Document missing coverage.
5. In a pull request describe the issue, change, tests and known limitations. Provide attribution, license terms and provenance for third-party material. Submit only contributions you can license under the project's [MIT license](LICENSE).

CI uses a read-only Windows job. It neither publishes builds nor authorizes a real console test.

## GitHub release titles

Use `PKG Nexus vX.Y.Z — PS4 PKG Sender for Windows` for the GitHub release title. Replace `vX.Y.Z` with the actual tag and put the release theme (for example, **Transfer Reliability**) at the top of the notes. This convention applies to future releases only. Keep tags, archive names and checksum filenames consistent with the existing packaging process.
