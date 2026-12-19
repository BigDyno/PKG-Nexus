# PKG Nexus v1.2.0 — Intelligent queue

Restore pending work, pause a live transfer and advance through a queue of games and updates. Manual confirmation remains the default.

## Using the queue

- Enable **Auto advance** to let Nexus submit the next row after verified transfer completion. It waits for a delayed receiver check and drains the HTTP session. Uncertain results, queue edits, cancellation, Stop After Current or a failed save can stop progression.
- On **rawblue33 V3.58**, use **Pause** and **Resume** while Nexus stays open. The same console task continues. Nexus reconciles receiver progress with unique file coverage, including update images and resumed transfers.
- After closing or interrupting Nexus, restore pending items or review the saved queue. Check PS4 Downloads before acting on an uncertain row. **Restart transfer** queues a new submission from the beginning and waits for you to start. No transfers start automatically at launch. Cross-launch byte resumption is unsupported.
- **Protocol log** also enables detailed queue decisions. Both start off each session. Nexus retains up to five detailed logs of up to 8 MiB each. Keep local queue files, backups, settings and logs private.

## Receiver evidence

The accepted rawblue33 V3.58 run completed three base games and three updates with four pause/resume cycles, five automatic transitions and six clean drains. All file bytes were covered. One resumed update switched to a remaining-byte counter. The last row correctly ended the queue.

Earlier **Classic** tests confirmed discovery and transfers with flatz v1.02 on PS4 Pro. Classic keeps its whole-file confirmation path. Native pause/resume and unattended update sequencing are unverified on flatz. Other receivers and forks are unverified. A completed transfer does not guarantee installation. Check the console.

## Windows x64

Download `PKG-Nexus-v1.2.0-windows-x64.zip` and compare its SHA-256 against `SHA256SUMS.txt` from a trusted source. Extract to a fresh folder. Run the unsigned `pkg-nexus.exe` as a normal user. The WebView2 loader is built in. Microsoft Edge WebView2 Runtime is required. Retain the bundled license and notices when redistributing. Use a trusted private IPv4 LAN and a compatible receiver installed separately.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| Portable ZIP | 4,151,687 | `AC875512FFF93BC38DC34B07750E52AC6121AD56DA64E79B3D8AEE80EFC1D103` |
| pkg-nexus.exe | 12,395,008 | `1A4DB73E30C9A04A27EE6510B526BA2C0181A625CA7AE64D0CAC51C889ABC0BF` |

The external manifest also covers `SBOM.cdx.json`. The manifest inside the ZIP covers the executable and bundled documentation.
