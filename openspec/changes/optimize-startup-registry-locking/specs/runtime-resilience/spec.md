# Runtime Resilience Specification

## ADDED Requirements

### Requirement: Startup failures are reported without panic

The server binary SHALL return a startup error when a configured listen address is invalid or cannot be bound, and SHALL log that error before exiting with a non-zero status.

#### Scenario: Invalid RTMP address

- **WHEN** `rtmp_addr` cannot be parsed as a socket address
- **THEN** startup returns an error containing the field name and invalid value

### Requirement: Registry callbacks do not execute while holding the registry mutex

The in-memory group registry SHALL snapshot registry entries before invoking callbacks supplied to `for_each` or `remove_if`.

#### Scenario: Callback reads the registry

- **WHEN** a `for_each` callback calls a read-only registry method such as `len`
- **THEN** the callback completes without deadlocking

### Requirement: Registry lock poisoning is recoverable

The in-memory group registry SHALL recover the inner map from a poisoned mutex instead of panicking during subsequent registry operations.

#### Scenario: Lock is poisoned

- **WHEN** a previous holder panicked while holding the mutex
- **THEN** later registry operations continue using the recovered map
