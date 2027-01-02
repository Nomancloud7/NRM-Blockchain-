# Black Chain Threat Model — Initial

## Assets
Consensus integrity and liveness; user funds and signing keys; token supply and contract permissions; stablecoin reserves and redemption; node availability; user account data; treasury/admin privileges; software supply chain.

## Threat actors
Remote attackers; malicious validators; compromised node operators; phishing/social engineering; malicious contract authors; insiders/admin key holders; bots and referral fraud; compromised dependencies/build pipeline.

## Core risks and controls
- Double-spend, conflicting finality, validator collusion: explicit consensus assumptions, quorum math, independent validation, simulation and safety monitoring.
- Private-key theft: local signing, secure storage, no key uploads/logging, transaction confirmation UX, wallet audit.
- Contract exploits: minimal code, checked arithmetic, invariant/property/fuzz tests, independent audits, no unnecessary upgradeability.
- Admin compromise: multisig, timelock, least privilege, hardware-backed keys, public event logs and recovery plan.
- Stablecoin depeg/reserve fraud: credible backing, independent reserve attestations, redemption, transparent collateral/oracle controls, stress scenarios and legal review.
- Network DoS: rate limits, resource caps, peer controls, backpressure, anti-spam fee policy and monitoring.
- Supply-chain attack: pinned dependencies, lockfiles, SBOM, signed releases, CI permissions minimization, protected branches and reproducible builds.
- Web account takeover / data breach: MFA, secure session controls, password hashing, validation, least privilege, encryption, backups and incident response.
- Referral abuse / privacy: server-side verification, anti-bot controls, clear consent and data minimization; never treat browser-local counts as real membership.

## Residual risk
Security is never absolute. Risk acceptance, test coverage, audit scope and incident handling must be published. This threat model is an initial draft and must be updated with the actual protocol, deployment and jurisdiction.
