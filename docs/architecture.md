# NRM Layer 1 architecture

**Status:** Initial proposal — for discussion, not an implementation commitment  
**Network status:** No NRM network is deployed.

## Design goals

NRM is envisioned as an independently operated Layer 1 with deterministic state transitions, transparent validator participation, modular components, and an upgrade process that is reviewable before activation. These goals need prototype evidence and community feedback before they become protocol requirements.

## Proposed component model

| Layer | Responsibility | Design direction |
| --- | --- | --- |
| Application | Transaction semantics, accounts, fees, governance, and state changes | Small, independently testable modules with explicit invariants |
| Execution | Deterministic validation and state transition | Identical inputs and state must yield identical results on every honest node |
| Consensus | Transaction ordering, block agreement, and finality | Evaluate a Byzantine fault-tolerant proof-of-stake protocol; define validator-set and timeout rules precisely |
| Networking | Peer discovery, gossip, and block/transaction propagation | Authenticated peer connections, bounded resource use, and abuse-resistant defaults |
| Storage | Blocks, application state, and indexes | Versioned schemas, reproducible migrations, integrity checks, and documented recovery |
| Interfaces | RPC, wallet integration, and explorer data | Read-oriented public APIs separated from privileged node operations |

## Candidate implementation approach

For an open-source prototype, evaluate Go with the Cosmos SDK and CometBFT. They provide reusable application and consensus components, but selecting them does not by itself establish NRM's safety, performance, or suitability. Pin exact versions only after a technical spike, dependency review, threat model, and documented architecture decision. Keep wallet and explorer clients independently deployable and avoid coupling consensus correctness to presentation services.

Alternatives should be compared against the same criteria: mature maintenance, auditable release history, deterministic execution, testability, upgrade discipline, resource requirements, and contributor accessibility. No external framework or version is approved by this proposal.

## Trust boundaries and invariants

- Consensus-critical code must not depend on wall-clock time, remote API responses, or nondeterministic local state.
- Every accepted transaction must be validated against explicit state and protocol rules.
- Public RPC and indexing services are untrusted interfaces; they must not hold validator signing keys or control consensus.
- Validator signing keys are separate from node operation and wallet keys.
- State migrations and protocol upgrades require versioned, reproducible procedures with a rollback or halt plan where safe rollback is possible.
- A node must fail closed on invalid signatures, malformed consensus data, and incompatible state versions.

## Upgrade and interoperability policy

Protocol upgrades should have a written specification, compatibility analysis, migration rehearsal, test vectors, and independent review before governance consideration. Interoperability bridges are out of initial scope: they add external trust assumptions and require a separate threat model and explicit approval.

## Open questions

1. Which execution and consensus stack best fits the project after comparative prototyping?
2. Which transaction model, account model, and fee policy are required by the intended use cases?
3. What minimum hardware and network requirements allow broad, independent validator operation?
4. Which governance and upgrade rules prevent rushed or opaque changes?

Record resolved decisions as architecture decision records before implementation hardens them.
