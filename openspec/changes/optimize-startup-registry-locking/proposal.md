# Optimize Startup Error Handling and Registry Locking

## Why

The current server entry point turns invalid listen addresses and bind failures into panics via `expect`, which is unfriendly for operators and harder to test. The in-memory group registry also executes caller callbacks while holding its mutex and uses `unwrap()` on lock acquisition, which makes lock poisoning a process-level panic and increases the chance that slow or re-entrant callbacks block unrelated registry operations.

Additional review findings that should be planned separately:

- Several protocol/session crates still contain Phase 2 TODO placeholders; public behavior should be marked explicit until implemented.
- The workspace test run passes but emits unused assignment/dead-code warnings in MPEG-TS, RTMP handshake, HLS, GB28181, remux, and server config code.
- HTTP API routing is built in the binary but not yet served, so operator-visible control plane behavior is incomplete.

## What Changes

- Replace panic-based startup failures with structured error returns and logged process exit.
- Add a small parser helper for listen addresses so invalid configuration is testable.
- Make the in-memory group registry recover poisoned locks and call registry callbacks outside the mutex.
- Add focused unit tests for address parsing and registry callback behavior.

## Impact

- No API or trait signatures change.
- Runtime behavior becomes more predictable on invalid configuration and lock poisoning.
- Registry callbacks can safely call back into read-only registry methods without deadlocking.
