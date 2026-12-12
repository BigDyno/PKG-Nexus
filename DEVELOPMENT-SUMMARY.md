# PKG Nexus v1.0.0

The stable build keeps the accepted rc.2 transfer implementation. Rust owns file authorization, package inspection, queue progression, the temporary HTTP server and receiver polling. The Tauri desktop hosts the embedded interface and Windows integrations.

The release changes version metadata and the displayed version. Packaging now remaps private build paths, checks Windows resources and the loader digest, collects licensing material and generates separate internal and download checksums. No dependency or settings format changes.

- [Architecture](ARCHITECTURE.md) and [security boundaries](THREAT-MODEL.md)
- [Automated results](TEST-RESULTS.txt) and [operator acceptance](PHYSICAL-VALIDATION.md)
- [Release decision and artifacts](RELEASE-READINESS.md)
- [Publication procedure](PUBLICATION.md) and [website handoff](WEBSITE-RELEASE-INFO.md)
