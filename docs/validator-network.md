# Validator network design

**Status:** Initial design proposal — parameters are not finalized  
**Network status:** No validator network is running.

## Objectives

The validator set should make blocks verifiable by independent operators, preserve safety during faults and network partitions, and avoid requiring specialized or permissioned infrastructure. Final membership, stake, rewards, and penalty parameters require simulation and public review.

## Consensus model to evaluate

Prototype a Byzantine fault-tolerant proof-of-stake consensus model with a deterministic validator set and weighted voting. Under the model's assumptions, safety requires less than one third of voting power to be Byzantine; liveness depends on more than two thirds of voting power being able to communicate and participate. These are consensus assumptions, not a guarantee against software defects, key compromise, or coordinated infrastructure failure.

Blocks should become final only after the consensus protocol's required commit quorum. The precise commit rule, validator rotation, timeouts, equivocation evidence, and recovery behavior must be specified and tested before any public testnet.

## Operator model

- Publish node requirements, reproducible build instructions, supported versions, and a documented upgrade window.
- Separate consensus signing keys from account keys and ordinary node credentials.
- Recommend hardware-backed signing where available, access controls, secure backups, and monitoring that does not expose key material.
- Encourage independent hosting, geographic and network diversity, and transparent operator disclosures.
- Expose read-only status and metrics separately from administrative and signing interfaces.
- Define safe behavior for missed blocks, double-sign evidence, chain halts, and software upgrades before activation.

## Threats and mitigations to validate

| Risk | Mitigation direction |
| --- | --- |
| Signing-key theft or double signing | Isolated keys, anti-double-sign protection, restricted access, tested recovery |
| Validator concentration | Public participation metrics, delegation transparency, and simulated concentration limits |
| Network partition or correlated outage | Diversity guidance, quorum monitoring, rehearsed halt/recovery procedures |
| Malicious or faulty software update | Reproducible releases, staged upgrades, independent review, rollback planning |
| RPC abuse or denial of service | Rate limits, bounded request costs, separation of public APIs from validator control plane |
| Unclear or unfair penalties | Publish evidence rules, appeal/governance boundaries, and test false-positive cases before enabling penalties |

## Parameters intentionally unspecified

Validator count, minimum bond, voting-power cap, reward rate, unbonding period, slashing conditions, and governance authority remain undecided. Do not enable real staking, rewards, or slashing until the rules are published, simulated, tested, and independently reviewed.

## Readiness gates

Before an open testnet: define consensus invariants, write threat models and incident runbooks, test network partitions and node recovery, audit key handling, and publish the exact limitations of the test environment. Testnet participation must use valueless test units and must not imply future rewards.
