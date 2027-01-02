# Black Chain Upgradeability & Quantum-Resistant Migration Plan

**Status:** Architecture proposal only. This document does not claim that upgrade mechanisms or post-quantum cryptography are implemented or audited.

## Goal

Black Chain / NRM should be maintainable over time: protocol rules, node software, wallet cryptography, and application services can evolve through controlled, transparent releases without silently changing user balances or weakening security.

## Core safety principles

1. **No hidden unilateral upgrades.** Protocol changes must be announced, versioned, reviewed, and approved through the governance process defined for the network.
2. **Consensus-critical changes are explicit.** Every node must agree on activation height/time and rules. Mixed-version behavior must be tested before activation.
3. **User assets are not upgrade-admin property.** Upgrade controls must never provide an undisclosed ability to seize, mint, freeze, or redirect user funds.
4. **No unaudited production upgrade.** Critical changes require reproducible builds, automated tests, testnet soak time, independent security review, release notes, and a documented rollback/forward-recovery plan.
5. **Emergency powers are narrow.** If emergency pause or mitigation exists, define its scope, quorum, expiry, public logging, and recovery process. It must not be a general asset-control key.
6. **Open and verifiable releases.** Publish source, version tags, checksums, release signatures, migration instructions, and known limitations.

## Upgrade layers

### A. Node software updates
- Semantic versioning and signed release artifacts.
- Compatibility matrix for current and previous node versions.
- Test upgrade from existing database/state; test restore from backup.
- Canary deployment on a small testnet group, then wider testnet, then governance-approved mainnet activation.
- Monitor block production, finality, peer connectivity, state roots, error rates, and resource use.

### B. Protocol / consensus changes
- Proposal includes motivation, exact rule changes, threat analysis, backward-compatibility impact, activation condition, test vectors, and implementation references.
- Run multi-client or multi-version testnet where practical.
- Require validator/operator notice and an agreed activation threshold.
- Reject unknown or conflicting protocol versions safely.
- Do not activate a consensus change solely through a web-admin toggle.

### C. Smart contracts and token systems
- Prefer immutable contracts for core value custody where feasible.
- If upgradeable contracts are used, disclose proxy/admin design, delay, governance threshold, upgrade event, and user exit path.
- Separate routine application updates from token contract authority.
- Test storage-layout compatibility and migration invariants.
- Never promise that a token price will rise or that users will earn returns.

### D. Wallet and cryptography migration
- Build crypto-agility into address/key metadata: algorithm identifier, key version, signature format, and migration status.
- Support a planned migration from classical signatures to NIST-standardized post-quantum signatures (e.g. ML-DSA), after library review and interoperability testing.
- Consider hybrid transition signatures only with a reviewed protocol design; avoid custom cryptographic combinations.
- Provide a user-authorized wallet migration flow with clear fees, recovery options, and phishing warnings.
- Do not reuse old private keys as post-quantum keys.
- Keep old verification rules only for a defined transition window and explicit policy; never downgrade silently.
- Assess signature sizes, transaction limits, block capacity, hardware compatibility, and denial-of-service implications before adoption.

## Required release checklist

- [ ] Threat model updated and security review completed
- [ ] Unit, integration, property-based, fuzz, and regression tests
- [ ] Consensus and state-transition test vectors published
- [ ] Upgrade / downgrade / interrupted-upgrade scenarios tested
- [ ] Database migration and backup restoration tested
- [ ] Testnet deployment and soak period completed
- [ ] Independent audit findings resolved or publicly documented
- [ ] Release artifacts reproducibly built and signed
- [ ] Governance approval and activation schedule published
- [ ] Monitoring, incident contacts, and recovery plan ready
- [ ] User-facing migration guidance and release notes published

## Implementation roadmap

1. Add protocol version and network configuration metadata to the Rust prototype.
2. Add deterministic state-transition tests and migration fixtures.
3. Create signed release and checksum workflow; protect release keys separately from admin accounts.
4. Establish a testnet upgrade rehearsal process before consensus changes.
5. Research and select vetted post-quantum cryptography libraries; implement behind an experimental feature flag only after review.
6. Run interoperability, performance, fuzzing, and security tests before any live activation.

## Important limitation

Upgradeable software can introduce bugs and governance risks. Quantum-resistant algorithms reduce certain future cryptographic risks but do not protect against compromised devices, stolen seed phrases, malicious software, implementation bugs, or social engineering. Black Chain is still a prototype; this plan is not a guarantee of security or production readiness.
