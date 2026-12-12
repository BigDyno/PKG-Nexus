# Precision Dark

PKG Nexus uses a single native window. The header identifies the app, the console strip shows the last check, and the package queue absorbs extra height. Transfer information stays close to the queue controls. Settings and diagnostics expand only when needed.

## Tokens

| Role | CSS token | Value |
| --- | --- | --- |
| Obsidian | `--bg` | #0C1017 |
| Midnight | `--panel` | #121822 |
| Graphite | `--raised` | #1C2735 |
| Nexus Mint | `--mint` | #68E4C3 |
| Platinum | `--text` | #F1F5F9 |
| Slate | `--muted` | #94A3B8 |
| Success | `--success` | #76E0AF |
| Warning | `--warn` | #FFD087 |
| Error | `--error` | #FF968E |

Use Segoe UI with tabular digits. Panel gaps are 12 px at default size and 8 px in compact mode. Surfaces use a one-pixel edge, a 12 px radius and a restrained shadow. Action buttons use 7 px corners. Mint fill identifies the primary action. Status words and marks accompany color. Keep visible keyboard focus, native checkbox behavior, arrow reordering and Escape for dialogs. Short transitions respect reduced motion.

## Components

- The folded N joins two edges of a package. Two separate diamond faces complete the mark. The master SVG lives in the source under branding. Run `scripts/icons.ps1` on Windows to regenerate the eight PNG sizes and seven-frame ICO. The taskbar and title bar retain native window behavior. No installer is distributed.
- The package label reserves a square image slot at 40, 46 or 52 px. Original filenames and IDs are available in the label tooltip. Long text truncates inside the flexible column. The row grip supports arrow keys and pointer movement. The queue header stays visible as the list scrolls.
- The transfer area uses a dark scrim over active artwork, an independent progress bar and compact metrics. The speed trace uses a moving 60-second horizontal window with a stepped power-of-two MiB/s ceiling, midline and 60 s label. It breaks across gaps. Completion replaces the trace with elapsed time and average speed.
- The console strip expands inline. Settings groups connection, queue, notifications and diagnostics. Activity preserves recent warnings when collapsed. The minimum window is 760×630 logical pixels. The standard size is 1040×750.

## Package identity

| Category | Symbol | Token | Local SVG in branding |
| --- | --- | --- | --- |
| gd · Base game | Controller | --mint #68E4C3 | nexus.svg |
| gp · Update | Up arrow | --steel #7DB5E8 | nexus-update.svg |
| ac · DLC | Plus | --violet #B5A1E5 | nexus-dlc.svg |
| Unknown | Parcel | --muted #94A3B8 | nexus-unknown.svg |
| Homebrew (reserved) | Code brackets | --champagne #D9B77D | nexus-homebrew.svg |

No reliable homebrew field is currently available. Keep this variant in the source asset family. Keep labels and symbols beside embedded, inherited and fallback thumbnails. Progress and the active row always use mint.

The five-second speed uses 24 px tabular numerals (19 px compact). Completion retains the last identity and replaces live metrics with aggregate values and a PS4 verification reminder. Failure, uncertainty and confirmation retain separate controls. A 215 px keyboard-accessible menu opens near the row or pointer. Read-only details wrap long values.

## Visual tests

The separate review ZIP includes baseline captures and labeled development scenarios. Synthetic mountain artwork and telemetry are fixtures. No third-party game images or demonstration controls are bundled in production.
