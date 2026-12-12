# Roadmap

## Validate v0.1.0

1. Validate the portable build under a standard Windows account on a clean machine, including SMB reads and firewall behavior.
2. With explicit authorization, confirm the compatibility matrix against rawblue33 3.53 and 3.58 and one classic receiver. Record field names and stop, retry and completion semantics without logging user data.
3. Measure large-file transfers from SSD and network storage, including interruptions, concurrent reads, CPU, memory and sustained throughput. Fix correctness and reliability issues before tuning.

## Deferred

Persistent SQLite library and queue management, crash recovery across restarts and a broader interface redesign are outside this release. Revisit them only after the single-transfer engine has been validated.
