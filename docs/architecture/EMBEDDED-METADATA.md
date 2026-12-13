# Read-only package previews

## Format evidence

The [LibOrbisPkg entry table](https://github.com/maxton/LibOrbisPkg/blob/master/LibOrbisPkg/PKG/Entry.cs), [entry IDs](https://github.com/maxton/LibOrbisPkg/blob/master/LibOrbisPkg/PKG/Enums.cs) and [SFO definitions](https://github.com/maxton/LibOrbisPkg/blob/master/LibOrbisPkg/SFO/ParamSfo.cs) informed an independent reader. See [Third-party notices](../../THIRD-PARTY-NOTICES.md) for the other reference projects. No decryption or general extraction code is included.

## Intake classification

The blocking intake worker reuses the existing read-only package handle, table limits and SFO parser to retain an optional category for every row, including offscreen entries. Duplicate category fields invalidate the optional metadata. This never decides file validity or authorizes transfer. Images still use the separate demand-driven preview path. Table count and offset come from the already validated header. This avoids rereading its first 32 bytes. Classification can still add two random reads per file for the table and plain SFO (up to 128 KiB each). SMB latency and cancellation during a blocking read require separate testing.

## Read contract

The desktop accepts a numeric queue ID and an active-preview flag. It obtains an authorized file reference under the model lock, releases the lock and reopens the same identity through the existing read-only validation path. A single blocking preview worker uses a separate semaphore. Transfers never await it. Windows may keep an already started share read blocked until the OS returns.

The reader accepts up to 4,096 big-endian 32-byte entries. It checks the declared table and selected payload extents against the file length, rejects duplicate target IDs and skips encrypted entries with the high bit of flags1 set. All other entries are ignored.

| ID | Entry | Use |
| --- | --- | --- |
| 0x1000 | param.sfo | At most 128 KiB, 256 records and 1,024 bytes per displayed UTF-8 field |
| 0x1200 | icon0.png | Visible queue thumbnail, maximum edge 112 pixels |
| 0x1006 | pic1.png | Active backdrop, maximum edge 640 pixels |
| 0x1220 | pic0.png | Active fallback when pic1 is absent or unreadable |

Only bounded, NUL-terminated SFO text is used. The reader checks provided content and title IDs against the header. The UI derives the displayed IDs from that validated header. Recognized categories gd, gp and ac map to base game, update and additional content. Other simple codes remain unclassified. Localized title tables and nonstandard layouts are outside scope.

Each still PNG is capped at 5 MiB, 2,048 chunks, 4,096 pixels per edge and 4,194,304 pixels total. Decoder allocation limits are 24 MiB with a separate 16 MiB output bound. Text and color profiles are ignored. Animated PNGs are rejected. Only freshly encoded resized pixels cross IPC as PNG data URLs. There is no asset server, package directory listing or disk cache.

The renderer observes visible labels, prioritizes the active entry, defers other reads while transferring and remembers 96 thumbnail results including misses. One backdrop slot retains the latest readable background until replacement or owner eviction. Scrolling back after eviction can request a new preview. The 350 ms status poll does not request artwork. Preview failure never writes to the transfer report. Missing artwork uses the local mark and absent titles fall back to the filename.

## Artwork inheritance in v0.4.1

Only recognized gd entries can supply pixels. Header IDs must match the uppercase content ID pattern, including two territory letters, four publisher digits, four title letters and five digits, a two-digit set and 16 alphanumeric suffix characters. Updates require an identical content ID. DLC can differ in the entitlement suffix. Multiple eligible queued bases disable inheritance. With no queued match, only one compatible session match is accepted. A queued match missing an image can use a single previous copy with the same full base ID.

The renderer chooses icon and backdrop independently. Own pixels win, followed by queued base, retained session pixels and local branding. Removal drops queue membership immediately. The 96-result insertion-order cache includes misses. Eviction removes donor indexing and any owned backdrop. Images are referenced directly. Matching has no I/O, decoding or effects on metadata or validation. A never-previewed or evicted base cannot supply images. A new readable background replaces the previous one. No title matching uses filenames. Homebrew cannot be reliably distinguished by current fields.
