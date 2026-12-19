# Troubleshooting PKG Nexus

**Check the PS4 before retrying a failed or uncertain submission.** A timeout may leave an active download. Retrying can create a duplicate. A receiver reporting 100% still requires separate verification of installation in Downloads.

## Match the receiver first

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Native discovery confirmed before stable promotion. Earlier transfers tested on PS4 Pro. |
| flatz v1.02 | Classic | 12800 | Native discovery confirmed before stable promotion. Earlier transfers tested on PS4 Pro. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

## Find and check a console

- **PS4 missing.** Check the selected PC interface and start RPI. A sleeping console may be silent. Discover Console uses UDP 987 and falls back to TCP 12800 and 12801 if no usable consoles reply. Choose Search Network if another receiver is missing. Use manual entry on subnets larger than 254 usable hosts or for custom ports.
- **Console visible without Select.** Check the receiver on the PS4. A reported running application cannot verify its API. Try Discover Console again or test the address and port manually.
- **Address changed.** Check the console IP before reconnecting. Select the new verified result or enter it manually. Names are unauthenticated.
- **Unexpected title or dependency result.** Refresh after changes on the console. Unknown means the result is inconclusive. Base presence cannot establish whether DLC or updates are installed. Return to All packages to review the full transfer order.

## Connection and transfer problems

- **No connection.** Start RPI. Confirm the actual port and choose the PC interface on the same private subnet. Check isolation on guest Wi-Fi and avoid unintended VPN routes.
- **Control succeeds but no bytes arrive.** Look for the first connection and parsed request in Activity. Check the return path to the selected PC interface. Keep firewall protections enabled and restrict any approved app access to the trusted private network.
- **Paused transfer.** Keep Nexus and the source available, then use Resume on the same task. If the receiver rejects a control or its state is uncertain, inspect PS4 Downloads. After closing Nexus, review the queue before deciding whether to restart from byte zero.
- **No automatic transition.** Check Auto advance, Stop After Current, queue changes and storage warnings. Use the [diagnostic guide](DIAGNOSTICS.md) to distinguish a receiver verification failure from a desktop decision.
- **Initializing.** Classic can briefly return empty statistics. Wait for the next poll. Repeated invalid responses re-enter retry handling. For a persistent error confirm the selected profile and inspect Downloads.
- **Package unavailable.** Check the source has not moved or changed. For SMB verify access through Windows as the same user. Slow or disconnected storage can delay operations. Re-add changed files after review.
- **Unexpected speed or size.** PC bytes include repeated requests and range reads. Queue averages use package bytes and elapsed transfer time. Compare storage and network conditions before attributing a slowdown.
- **Missing artwork.** Encrypted, unsupported or malformed images use a local fallback. Ambiguous title matches cannot supply inherited art.
- **Startup or display issues.** Extract the verified ZIP to a new folder and keep the licensing notices. No adjacent loader DLL is required in v1.1.1. Verify WebView2 and the ZIP hash. Keep Windows protections enabled. Close the app before resetting private settings as described in README.md.

For a reproducible problem enable the session-only protocol log and follow [Diagnostics](DIAGNOSTICS.md). Remove private information before sharing. See [Security](../../SECURITY.md) for sensitive reports.
