# Development roadmap

## 1.1.0 · local stable preparation

The operator reported successful native discovery on both supported receivers with beta.3. The stable build preserves that implementation. See the [release notes](../release/RELEASE-NOTES.md) and [validation summary](DEVELOPMENT-SUMMARY.md). The operator completed the final smoke test and approved application publication.

## Beta.2 · previous review

Repeat discovery and manual verification on the same authorized interface for Classic v1.02 and recommended rawblue33 V3.58. Check the [aggregate diagnostic categories](CLASSIC-DISCOVERY.md) against observed outcomes and review [beta.2 results](BETA2-TEST-RESULTS.txt). The operator reported Classic detection. Confirmation of the specific corrected failure path remains open. No expansion to other receiver protocols is planned in this correction.

## Beta.1 · previous findings

The operator confirmed rawblue33 discovery worked. Classic discovery missed the running receiver while a targeted manual check succeeded.

Review the [implementation](DEVELOPMENT-SUMMARY.md), [test transcript](BETA1-TEST-RESULTS.txt) and [hardware checklist](BETA-VALIDATION.md). Evaluate automatic title disclosure, reconnect after DHCP changes, launch with missing interfaces, cancellation and transfer priority. Check filtered removal, receiver history privacy, partial results and intake responsiveness on large local and trusted SMB folders.

## Alpha evidence

The operator confirmed discovery in alpha.1 and manual Console Check in alpha.2 on rawblue33 V3.58. Keep [alpha.1 results](ALPHA-TEST-RESULTS.txt), [alpha.2 results](ALPHA2-TEST-RESULTS.txt) and the [alpha checklist](ALPHA-VALIDATION.md) separate from beta validation. Classic v1.02 transfer evidence predates these console intelligence changes.

## Later evaluation

Continue [stable follow-up testing](../release/PHYSICAL-VALIDATION.md) for additional Windows environments, long queues and storage interruptions. Signing remains open.
