# Secure, modular development roadmap

**Status:** Proposed sequencing — no launch dates or production releases are promised.

Work should advance only when the evidence and security gates for its phase are met. Keep protocol work in small modules with documented interfaces, reproducible builds, and reviewable changes. A phase may pause or return to research if a gate fails.

## Phase 0 — Scope and design

- Gather use cases and compare existing open-source Layer 1 frameworks before writing consensus code.
- Write architecture decision records, threat models, trust boundaries, and the provisional coin specification.
- Establish contribution guidelines, code ownership for critical modules, dependency policy, and a vulnerability reporting process.
- **Gate:** Public review of scope and unresolved risks; no asset issuance or network launch.

## Phase 1 — Local prototype

- Build a minimal deterministic state-transition prototype with valueless local test units.
- Add unit tests, property-based tests for critical invariants, fuzzing for parsers and transaction validation, and reproducible test fixtures.
- Keep consensus, application logic, RPC, and indexing interfaces separable.
- **Gate:** Independent code review; tests for invalid input, state migration, and node restart/recovery; no public network.

## Phase 2 — Internal multi-node test

- Exercise block production and finality across isolated nodes and simulated network faults.
- Measure resource use, test partitions, restarts, invalid messages, and version mismatches.
- Document operator setup and incident handling. Do not promise rewards or use real funds.
- **Gate:** Threat-model review, dependency/license review, reproducible build, and documented resolution for critical findings.

## Phase 3 — Public testnet, only after approval

- Publish testnet genesis, limitations, upgrade policy, data reset policy, and valueless test-token notice.
- Invite independent operators, collect failure reports, and rehearse coordinated and emergency upgrades.
- Commission external security reviews appropriate to the maturity and risk of the software.
- **Gate:** Explicit project approval; all critical/high-severity findings addressed or publicly tracked with a justified block on release; incident and shutdown plans ready.

## Phase 4 — Production readiness decision

- Review testnet evidence, consensus assumptions, validator distribution, audit results, and operational readiness.
- Finalize and publicly review any native-coin and governance specifications separately from implementation.
- Obtain appropriate legal and compliance review before any asset distribution or production network decision.
- **Gate:** A separate, recorded approval is required. Mainnet and asset launch are not authorized by this roadmap.

## Engineering safeguards throughout

- Use least privilege, secret-free test fixtures, protected release credentials, and no production keys in source control or CI logs.
- Pin and review dependencies; track advisories, licenses, and maintainers for consensus-critical packages.
- Require focused tests and review for protocol changes; use backward-compatibility and migration tests for state changes.
- Maintain a security contact and coordinated disclosure process before inviting external vulnerability reports.
- Avoid unaudited bridges, custodial services, public sale mechanisms, and production signing infrastructure in the initial scope.
