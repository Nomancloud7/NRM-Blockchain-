# NRM core implementation roadmap

**Status:** Proposed sequence; no dates, launch commitments, or authorization to issue an asset
**Current state:** Documentation only. No blockchain core implementation exists.

This roadmap sequences a modular Layer 1 prototype while keeping the first phase dependency-free. "Dependency-free" applies to initial design and simple deterministic fixtures; it must not be interpreted as permission to implement cryptography, consensus, or production storage primitives from scratch. Adopt maintained, reviewed libraries only after a dependency and security decision.

Each phase has an explicit exit gate. Stop or return to an earlier phase if evidence is missing. Completion of a phase does not imply readiness for public deployment.

## Phase 0 — Define protocol boundaries

**Work**
- Review the [core architecture](layer1-core-architecture.md) and list assumptions that affect correctness or interoperability.
- Create ADRs for language, framework strategy, canonical encoding, cryptographic interfaces, state model, and consensus candidate.
- Define module interfaces and a threat model before writing protocol code.
- Decide what the first prototype excludes: general-purpose contracts, bridges, public staking, wallet custody, and real asset issuance.

**Exit gate**
- Each open decision has an owner, documented alternatives, and a review path.
- No production cryptographic or consensus algorithm is implied by an unreviewed placeholder.

## Phase 1 — Dependency-free deterministic model

**Work**
- Implement only pure data models and a small transfer-state simulator using clearly labeled, valueless fixture units.
- Use checked integer arithmetic, explicit error results, canonical test fixtures, and deterministic execution.
- Keep in-memory state and hand-authored test data behind interfaces; do not generate or store real private keys.
- Add example transitions for valid transfers, insufficient balance, stale nonce, malformed values, self-transfer, and overflow boundaries.

**Exit gate**
- Repeated execution from identical input produces byte-for-byte identical results.
- Tests establish the chosen accounting and nonce invariants.
- No network server, persistent wallet, live token, or real validator key is introduced.

## Phase 2 — Encoding and transaction validation

**Work**
- Select and document canonical encoding and domain-separated transaction identifiers through an ADR.
- Select maintained cryptographic libraries only after review; define signer/verifier interfaces without embedding private keys in node code.
- Implement strict structural validation, chain separation, nonce checks, bounded size, and deterministic fee calculation once policy is approved.
- Add malformed-input fuzzing and cross-implementation-compatible test vectors.

**Exit gate**
- Valid and invalid test vectors are published with expected results.
- Signatures cannot be replayed across the configured chain or protocol purpose.
- No custom cryptographic primitive is used.

## Phase 3 — Block execution and state commitment

**Work**
- Define exact block/header encoding, transaction ordering, root construction, limits, and version rules.
- Apply ordered transactions to an isolated parent-state view and produce deterministic results and a state commitment.
- Add state snapshots and a storage abstraction; initially use a simple local development backend selected by ADR.
- Test replay, restart, interrupted writes, schema version mismatch, and deterministic migration behavior.

**Exit gate**
- Independent implementations derive the same block identifier, transaction commitment, results, and state commitment from fixtures.
- Crash recovery never reports a partially applied block as committed.

## Phase 4 — Consensus simulation

**Work**
- Select a maintained BFT consensus implementation or a formally reviewed protocol through an ADR.
- Simulate proposal, voting, round changes, validator-set transitions, partitions, delayed messages, restarts, Byzantine voting power, and equivocation.
- Use fixed, artificial validator identities and valueless units; no stake, rewards, or slashing.
- Document safety and liveness assumptions and operational halt/recovery behavior.

**Exit gate**
- Consensus behavior and commit-certificate validation have independent review.
- Fault tests demonstrate the specified safety properties under stated assumptions; performance claims are measured rather than assumed.

## Phase 5 — Local multi-node prototype

**Work**
- Connect local nodes with bounded peer messages and version-aware block propagation.
- Keep RPC read-only and submission-only endpoints separate from privileged administration.
- Add metrics, structured logs with secret-safe handling, resource limits, and operator runbooks.
- Rehearse upgrades, invalid-message handling, partitions, node replacement, and recovery.

**Exit gate**
- Reproducible local setup, end-to-end tests, threat model, and incident procedures are reviewed.
- No public testnet, production signing infrastructure, or financial asset is enabled.

## Phase 6 — Public testnet readiness review

This phase is a decision point, not automatic deployment.

**Required evidence**
- Independent security review and a documented resolution plan for findings.
- Reproducible builds, dependency/license/advisory review, genesis and reset policy, and explicit testnet limitations.
- Public validator operating requirements, key-safety guide, shutdown and recovery process, and vulnerability disclosure contact.
- Test units clearly labeled as valueless and not redeemable; no implied rewards.
- Separate explicit approval for public network operations.

No mainnet, real token, sale, distribution, or financial rewards are authorized by this roadmap. A production launch would require a separate proposal, review, and explicit approval.

## Ongoing engineering controls

- Keep commits small and module boundaries explicit; require review for consensus, transaction, and state-migration changes.
- Run deterministic unit and integration tests, property and fuzz tests for parsers and arithmetic, and fault-injection tests for consensus and storage.
- Pin dependencies and review maintenance, release provenance, licenses, and advisories before adoption.
- Keep production secrets and signing keys out of source, test fixtures, build logs, and public RPC services.
- Document every protocol change, compatibility effect, migration, and rollback or halt option.
