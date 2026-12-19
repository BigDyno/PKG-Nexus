PKG Nexus 1.2.1
Transfer Reliability - Portable Windows x64

Send legally obtained single-file PS4 packages and homebrew to a compatible
Remote Package Installer (RPI) on your own trusted local network.

Getting started
1. Compare the ZIP's SHA-256 with the release manifest obtained through a
   trusted channel. The executable is unsigned. Extract the entire archive
   into a new user-controlled folder. The executable runs on its own.
   It includes the static WebView2 loader. Do not add a loader DLL.
   Retain the license and notices when sharing the software.
2. Use Windows x64 with Microsoft Edge WebView2 Runtime installed.
   https://developer.microsoft.com/microsoft-edge/webview2/#download-section
   Run pkg-nexus.exe as a normal user. No developer tools are needed.
   SmartScreen may warn about an unknown publisher. Keep Windows security
   enabled. Stop if the source or checksum cannot be verified.
3. Start the receiver on your PS4. Under Console, select the PC interface
   on the same private IPv4 subnet and enter the console IP and actual port.
   Recommended receiver: rawblue33 V3.58 (usual port 12801).
   Classic (12800) was transfer-tested with flatz v1.02 on PS4 Pro.
   rawblue33 V3.53 and other versions or forks are unverified.
   The operator confirmed native discovery with both supported receivers.
   The receiver may report Initializing several times before progress
   appears. Valid startup replies allow automatic progression later.
   Alternatively, choose Discover Console on a trusted private subnet
   of up to 254 hosts. A single UDP broadcast on port 987 looks for PS4s.
   No reply leaves console state unknown. A TCP search on 12800 and 12801
   runs if no usable console replies. Search Network repeats discovery
   using TCP alone. It replaces the list. Names and apps are untrusted.
   Confirm the address before selecting a verified receiver.
   Classic compatible means the application lookup passed. The exact
   version may be unknown. Select to recheck before use. On a missed
   receiver, try manual entry. Settings > Protocol log adds one aggregate
   discovery summary per search without recording scanned addresses.
4. Confirm the address before testing or reconnecting. The last verified
   destination is restored without making a connection. Use Discover Console
   if your network changes. Check the PC interface first.
   Automatic Console Check is ON by default in Settings. After verification,
   queue additions and transfers it sends distinct title IDs to the selected
   receiver over unencrypted LAN HTTP when idle. Disable before verification
   for manual checks only. Refresh after external changes. Results cannot
   verify versions, updates or DLC. Dependency warnings are advisory.
   Review folder selections and order. Filters affect visible packages only.
   Select All packages to reorder or clear. Start queue submits real
   installation requests in full queue order regardless of filtering.
5. Keep the PC, console and storage awake. A completed transfer means the
   receiver reported completion. Verify installation in PS4 Downloads.
   In manual mode verify the PS4 has finished using the file before
   confirming the next item. Auto advance is opt-in and waits for another
   complete, error-free reading of the same task after four seconds.
   The listener must drain without delivery failures or missing bytes.
   Repeated or interrupted reads alone do not prevent advancement.

Pause and queue recovery
- Pause and Resume control the same live task on supported receivers.
  Keep the app open. Both profiles use the same transfer checks.
  A resumed update may report only its remaining bytes. Nexus accounts
  for prior progress on the same task. The operator tested six games
  and updates on Classic before the version change. Earlier RawBlue
  V3.58 testing used the v1.2.0 R4 implementation.
- On reopening Nexus, restore pending packages or review uncertain rows.
  Locate moved files when prompted. Check PS4 Downloads before choosing
  Restart transfer. A restart submits a fresh request from the beginning
  after you select Start. Reopening Nexus never starts a transfer.
- A settled queue can clear automatically. Recovery cannot resume a
  partially transferred package after the application closes.

Troubleshooting and privacy
- If the PS4 cannot download, check the selected adapter, subnet, guest
  network isolation and inbound access for the app on the trusted network.
  Keep firewall protection enabled. Never forward ports to the Internet.
- If submission is uncertain, inspect Downloads before retrying. Cancellation
  is best effort. Closing ends sharing. A console task may still exist.
- HTTP traffic is unencrypted. Peer checks rely on IP addresses. Use only
  trusted networks and storage. Header checks cannot verify package safety.
- Activity shows PC events. After testing a compatible rawblue33 V3.58
  receiver, open Receiver logs and choose Refresh Receiver Logs to view
  potentially private history. Only aggregate counts can be copied via the
  viewer. Inventory and receiver history are never saved by PKG Nexus.
- Settings and logs live in %LOCALAPPDATA%\local.pkgnexus.desktop.
  Settings and queue files can contain private paths, addresses, file
  identifiers and task information. Keep the backup private too.
  Protocol log also enables detailed auto-advance diagnostics. Both are
  off at launch. Up to five auto-advance logs are retained, each limited
  to 8 MiB. Review logs before sharing. Clipboard history may retain
  copied filenames and IDs.

Transfer speed depends on source storage, network and receiver behavior.
Keep dependent packages in order and verify the results on the PS4.

See LICENSE and licenses/ for attribution and component terms.
PKG Nexus is independent of Sony Interactive Entertainment.
