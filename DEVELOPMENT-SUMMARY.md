# PKG Nexus v1.0.0-rc.2

This patch corrects Classic v1.02 initialization and recovered Activity headlines. The first known startup placeholder carries no transfer statistics. Subsequent invalid responses retain the normal retry behavior. The [release report](RELEASE-READINESS.md) lists changed files and separates rc.1 hardware observations from rc.2 automated coverage.

## v1.0.0-rc.1

The feature freeze preserves the v0.4.1 behavior described below. See [Release readiness](RELEASE-READINESS.md) for current build evidence, distribution changes, risk review and pending hardware checks.

## v0.4.1 · Precision Polish

12 December 2026 · Windows x64 · Local baseline a408791. The v0.4.0 portable ZIP is preserved. Performance work remains deferred.

## What changed

Compact labels combine a controller for base games (gd), an arrow for updates (gp), a plus for DLC (ac) and a neutral package for unknown data. The champagne homebrew SVG is reserved because the existing metadata cannot reliably classify homebrew. See [Design system](DESIGN-SYSTEM.md).

Thumbnails and backgrounds independently prefer own art, then compatible queued and session bases, then local branding. Strict content ID checks and ambiguity rejection can leave valid relatives unmatched. No extra package reads discover matches. Eviction or a later background can remove a match. Limits remain 96 thumbnail results and one background. See [Preview rules](EMBEDDED-METADATA.md).

The dashboard labels a stepped 60-second trace, enlarges the five-second rate and retains completed package identity with aggregate statistics. Receiver completion still requires verification on PS4. Right-click or Shift+F10 opens details, copy, Explorer and protected removal actions. Window preferences preserve normal size, location and maximization with work-area checks.

## Scope and verification

Only engine/src/package.rs gained a borrowed source-path accessor. RPI, HTTP, transfer, preview parser, validation behavior, diagnostics, queue and scanner remain unchanged. Desktop main and settings implement ID resolution, Explorer revalidation and backward-compatible placement. No new dependencies, privilege grants, services or public releases.

All 77 distinct tests passed. See [Testing](TESTING.md) for Windows captures, profile and advisory checks, the unavailable symlink privilege and physical checks still needed. No console was contacted. The unsigned build needs WebView2. With authorization, test a related base, update and DLC on V3.58 in both queue modes. Check taskbar clearing, cancellation, late callbacks, independent artwork, transfer totals and actual installation on the console.

Local outputs under artifacts use prefix PKG-Nexus-v0.4.1 with windows-x64.zip, source.zip, screenshots.zip and SHA256SUMS.txt suffixes.
