# PKG Nexus contributor instructions

Keep the engine independent of the desktop. Use the build and validation commands in README.md and docs/development/TESTING.md. Build the embedded UI before workspace tests. Keep Cargo.lock and package-lock.json current.

Preserve the LAN boundary, explicit file authorization, read-only handles and separation of HTTP byte counters from receiver progress. Keep diagnostics free of user data. Add loopback mock tests for protocol changes. Do not contact a physical console or submit a real installation without explicit authorization. Do not inject payloads, weaken firewall policy, publish artifacts or add cloud requirements.

Review license terms before importing any reference code. Record provenance and preserve notices. Keep release documentation and the compatibility matrix consistent with verified behavior.
