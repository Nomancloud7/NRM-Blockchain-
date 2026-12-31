# NRM Layer 1 core architecture

**Status:** Design proposal; not an implementation specification or launch commitment
**Network status:** No NRM node, protocol implementation, testnet, mainnet, or native asset is running.

This document expands the initial [architecture overview](architecture.md) into a proposed modular core. All data structures, consensus behavior, economics, and interfaces below are conceptual. No code in this repository implements them. Parameters intentionally marked undecided must be resolved through public review and architecture decision records (ADRs) before they become protocol requirements.

## 1. Design goals and constraints

The initial core should:

- Give every honest node deterministic state transitions from the same parent state and ordered transactions.
- Separate consensus-critical logic from networking, RPC, indexing, wallets, and operator tooling.
- Make transaction intent, authorization, fees, and replay protection explicit.
- Keep protocol parameters versioned and upgrades observable and reviewable.
- Begin with a narrow account-and-transfer application; defer general-purpose smart contracts, bridges, and production staking.
- Remain dependency-free during the initial design and prototype phases. A production cryptographic implementation must use a vetted, maintained library rather than bespoke cryptography.

These are design objectives, not verified guarantees. The consensus family, wire format, canonical encoding, cryptographic algorithms, execution environment, language, and production storage engine remain subject to comparative research and ADRs.

## 2. Logical modules and trust boundaries

| Module | Responsibility | Must not do |
| --- | --- | --- |
| `protocol` | Versioned parameters, identifiers, limits, and canonical type definitions | Make hidden configuration changes or depend on local environment |
| `encoding` | Canonical serialization and domain-separated hashes for protocol objects | Accept ambiguous encodings or rely on map iteration order |
| `accounts` | Address derivation interface, account authorization, nonce and balance rules | Expose private key material to node services |
| `transactions` | Decode, structurally validate, authorize, and execute application transactions | Trust a mempool check as consensus validation |
| `state` | Read a versioned state view and apply an atomic deterministic state transition | Perform network, clock, filesystem, or nondeterministic calls during execution |
| `block` | Header/body structure, transaction commitments, and block validity checks | Claim finality based only on a proposer signature |
| `consensus` | Validator-set view, proposal/vote state machine, commit certificates, and safety checks | Accept conflicting commits or infer votes from transport messages |
| `storage` | Persist blocks, commit metadata, and recoverable state snapshots | Treat partially written state as committed |
| `p2p` | Peer discovery and bounded propagation of candidate data and consensus messages | Give peers authority to change local consensus rules |
| `rpc` | Expose bounded, documented read and submission APIs | Share privileged validator controls through public endpoints |
| `indexer` | Build optional query-oriented views from committed blocks | Become a source of consensus truth |
| `wallet` | Construct and locally authorize user transactions | Send secrets to RPC, explorer, or website services |

Consensus and application execution are deterministic core boundaries. `p2p`, `rpc`, and the indexer are untrusted adapters. Only committed blocks and the application transition rules determine canonical state; an RPC response or index database is a convenience, not proof by itself.

### Dependency direction

```text
wallet / explorer / operator tools
                 |
           public RPC
                 |
        node service adapters
       /          |          \
    p2p         storage       indexer
       \          |          /
       consensus <-> block
                  |
             transactions
                  |
              state / app
```

The diagram is conceptual. Define interfaces and permitted dependency direction before selecting packages or introducing cross-module imports.

## 3. Block model

### 3.1 Proposed block envelope

A block is a canonical, versioned envelope containing a header, an ordered transaction list, and consensus commit evidence. Exact wire representation and hash algorithms are undecided.

| Header field | Purpose |
| --- | --- |
| `protocol_version` | Selects the validation and encoding rules for this block |
| `chain_id` | Separates this network's signed data from other networks |
| `height` | Monotonically increasing block position; genesis has a separately specified height |
| `parent_block_id` | Identifies the committed parent block |
| `time` | Proposer-supplied protocol timestamp subject to explicit validation bounds; not a source of randomness |
| `transaction_root` | Commits to transaction IDs in canonical block order |
| `state_root` | Commits to the deterministic application state after executing the block |
| `validator_set_id` | Identifies the validator set used for this height and round |
| `proposer_id` | Identifies the validator selected by the consensus rules |

The `block_id` should be derived from a domain-separated canonical header encoding. Whether it hashes the header only or includes another committed object must be specified in the block-format ADR. Consensus commit evidence should bind to the exact chain, height, round, and block ID; it must not be mutable without invalidating the commitment.

### 3.2 Block validity

A node should reject a candidate block unless all of the following hold:

1. The protocol version is supported and the chain ID matches local configuration.
2. The parent is the expected committed block and the height follows the parent.
3. The proposer and validator-set identifier are valid for the consensus round.
4. Header time satisfies the chosen deterministic bounds; local wall-clock time must not alter execution results.
5. Transaction count, encoded size, and per-transaction resource limits are within protocol limits.
6. Every transaction is canonically encoded, unique where required, authorized, and valid against the correct state view.
7. The transaction root matches the ordered transactions.
8. Re-executing the transactions from parent state produces the declared state root.
9. Commit evidence is valid under the finalized consensus rules.

The exact timestamp rule, maximum block size, transaction ordering policy, root construction, duplicate definition, and resource accounting are open decisions. They must be deterministic and tested across independent implementations.

### 3.3 Genesis and block lifecycle

Genesis configuration is a versioned input, not a special bypass around validation. A genesis specification must fix the chain ID, initial protocol version, initial application state, initial validator-set policy, and deterministic genesis commitment. No NRM genesis file or allocation exists today.

Proposed lifecycle:

1. Peers exchange bounded candidate transactions.
2. A proposer selects an ordered candidate set under the block-size and fee policy.
3. Validators independently validate and execute the proposal.
4. Consensus votes bind to the proposed height, round, and block ID.
5. A block becomes committed only when the consensus commit rule is satisfied.
6. The node durably records commit metadata and state in a crash-safe order.
7. RPC and indexer adapters expose the committed result, clearly distinguishing committed data from pending submissions.

The storage transaction and recovery protocol must ensure a crash cannot leave the node reporting a block as committed while its application state reflects a different height.

## 4. Transaction model

### 4.1 Initial transaction envelope

The first application prototype should support a small set of explicit transaction types, initially a native-value transfer. Do not add a virtual machine or arbitrary contract execution until the account, fee, replay, and upgrade rules are stable.

Proposed signed transaction fields:

| Field | Purpose |
| --- | --- |
| `transaction_version` | Selects transaction encoding and validation rules |
| `chain_id` | Prevents cross-network replay |
| `sender` | Account authorized to spend and advance the nonce |
| `nonce` | Sender's next expected sequence number |
| `valid_until_height` | Optional bounded expiry to limit stale transaction retention |
| `fee_limit` | Maximum fee the sender authorizes for this transaction |
| `type` and `payload` | Typed action, initially a transfer with recipient and amount |
| `authorization` | Signature or other explicitly selected authorization proof |

The signed message must use canonical encoding and a domain separator containing at least the chain ID and transaction purpose. The precise address scheme, signature format, encoding, and hash algorithm are undecided and require cryptographic review. Do not implement cryptography from scratch.

### 4.2 Validation and execution

Separate cheap structural checks from state-dependent checks, but repeat all consensus-relevant checks during block execution. A successful mempool admission is not proof that a transaction remains valid.

For an initial transfer, deterministic execution should:

1. Verify canonical form, supported version, correct chain ID, valid type, size limits, and authorization.
2. Require the exact next sender nonce; reject stale and future nonces unless a separately specified queue policy applies outside consensus.
3. Require a positive amount and enforce integer range and denomination rules without floating-point arithmetic.
4. Compute the fee using the protocol's defined deterministic schedule and enforce `fee_limit`.
5. Check that the sender can cover amount plus fee without underflow or overflow.
6. Debit sender, credit recipient, advance sender nonce, and apply the fee destination atomically.
7. Emit deterministic execution results and update the application state commitment.

If sender and recipient are the same account, zero-value behavior, maximum amount, fee rounding, self-transfer behavior, and whether a failed execution consumes a nonce or fee must be specified before implementation. One rule must be applied identically by all nodes; clients must not infer it.

### 4.3 Mempool is not state

The mempool is a local, replaceable queue for uncommitted transactions. It may apply admission heuristics, per-account limits, expiry, fee prioritization, and peer rate limits, but these policies must never change block validity or committed results. Nodes should bound memory and CPU spent on invalid submissions and avoid promising a transaction will be included.

## 5. Chain state and state transitions

### 5.1 Initial application state

An account-based prototype may represent:

```text
Account {
  balance: unsigned integer in base units
  next_nonce: unsigned integer
  authorization_descriptor: versioned public authorization data
}
```

The state also contains versioned application parameters, the active validator-set reference when staking is introduced, and any deterministic fee accounting required by the selected economics. This is a conceptual shape; storage layout, serialization, address mapping, and state commitment format are undecided.

### 5.2 Transition contract

Define application execution as a pure conceptual function:

```text
transition(parent_state, ordered_transactions, protocol_parameters)
  -> (new_state, deterministic_results)
```

For identical canonical inputs, every conforming implementation must derive identical outputs. Execution must not read local time, environment variables, files, remote services, process-specific randomness, or unordered collections. Any future randomness, contract execution, or external data dependency requires a separate protocol design and threat model.

Transactions within a block execute in committed order. Each transaction observes the effects of earlier successful transactions in that block. The transition either commits the whole valid block atomically or leaves parent state unchanged; partial block application must never be reported as committed.

### 5.3 Persistence, proofs, and recovery

Initially use a simple storage abstraction behind a narrow interface; the first prototype may use in-memory state and deterministic fixtures. Production durability and database selection require separate evaluation. The state root must commit to a fully specified canonical state representation; the tree structure and proof format remain undecided.

Recovery should verify the last durable commit, replay or restore from a verified snapshot under explicit rules, and halt on inconsistency rather than silently accepting a mismatched height or root. Snapshot import needs integrity verification, version checks, size bounds, and a documented trust model.

## 6. Validator consensus design

### 6.1 Candidate model

Evaluate a round-based Byzantine fault-tolerant proof-of-stake protocol. A height progresses through proposal, prevote, and precommit-like voting phases with deterministic validator-set selection and timeout rules. A block is committed only when the protocol's defined commit certificate contains a quorum of valid voting power for the same chain, height, round, and block ID.

For a conventional weighted BFT model, the safety argument generally assumes less than one third of voting power is Byzantine, while liveness depends on more than two thirds being able to participate and communicate under the model's synchrony assumptions. These bounds are conditional: they do not prove safety of NRM software, key custody, validator independence, network health, or economic incentives.

### 6.2 Required consensus rules

Before implementation, an ADR and formal review must define:

- Validator identity, public-key registration, set activation height, and deterministic ordering.
- Voting-power calculation, caps, minimum participation, and rounding.
- Proposer selection and fairness properties.
- Vote and proposal signatures, domains, and replay protection.
- Locking, unlocking, round changes, timeout progression, and safe recovery after partitions.
- Quorum calculation and exact commit-certificate format.
- Validator-set changes and the delay between an application update and consensus activation.
- Equivocation evidence, adjudication, appeals or governance, and any penalties.
- Chain halt behavior and authorized, transparent recovery procedures.

Do not treat peer reputation, RPC output, or proposer identity alone as a consensus proof. Nodes must independently validate votes and certificates against the correct validator set and height.

### 6.3 Staking is deferred

The protocol may eventually use bonded stake to weight validator voting, but real staking is explicitly out of the initial prototype. Bonding, unbonding, rewards, slashing, delegation, validator entry/exit, and governance authority remain unspecified. Simulate concentration, correlated failures, churn, and adversarial behavior before considering public testnet staking; use only valueless test units.

## 7. Native coin economics

There is no issued NRM coin, token contract, genesis allocation, sale, market, or reward program. Names and parameters below are proposals only; they do not create an asset.

### 7.1 Provisional denomination

The earlier [native coin proposal](native-coin.md) uses `NRM` as a provisional display name/ticker and `unrm` as a placeholder base denomination with a proposed six decimal display precision. Those choices are not final, ticker uniqueness is not established, and no balances or exchange value exist.

### 7.2 Economic rules still to decide

Before writing production monetary code, publish reviewed rules for:

- Genesis supply, issuance schedule, and whether supply is capped.
- Fee denomination, deterministic fee schedule, rounding, congestion policy, and fee destination.
- Whether fees are burned, paid to validators, or split; any mechanism must have explicit accounting invariants.
- Validator bonding, rewards, unbonding, and penalties, if staking is ever approved.
- Governance authority and the process for changing monetary parameters.
- Genesis distribution methodology, if any, with a transparent and independently reviewable record.

No initial supply, allocation, inflation rate, reward rate, price, or valuation is selected here. A prototype should use clearly labeled, valueless local fixtures only. Avoid floating-point arithmetic for balances and fees; define integer widths, overflow behavior, precision, and conservation invariants before implementation.

### 7.3 Accounting invariants to test

The initial economic model should express and test invariants such as:

- No transaction can create value except through an explicitly specified issuance transition.
- A transfer debits and credits the same amount, with fees accounted for separately.
- Balances never underflow or exceed the defined numeric range.
- Nonces advance only under the documented success/failure rule.
- Fee collection or burning is accounted for exactly once.
- Total supply changes only through explicitly authorized, deterministic protocol transitions.

These are candidate invariants; final tests must match the adopted economics.

## 8. Security and operational considerations

### 8.1 Threats to address

| Threat | Required design and test direction |
| --- | --- |
| Malformed or ambiguous encodings | Canonical encoding, strict parser limits, fuzzing, cross-implementation test vectors |
| Replay across chains or purposes | Chain-bound, versioned, domain-separated signed messages |
| Unauthorized spending or key theft | Vetted cryptography, local wallet signing, least privilege, secure key-storage design |
| Integer overflow, fee bypass, nonce races | Checked integer arithmetic and invariant/property tests |
| Consensus equivocation or partition | Formal consensus assumptions, conflict tests, quorum monitoring, halt/recovery runbooks |
| Denial of service | Bound message sizes, transaction complexity, queues, RPC cost, peer resources, and state growth |
| State corruption or inconsistent crash recovery | Atomic commits, integrity checks, verified snapshots, fail-closed recovery |
| Unsafe upgrades or dependency compromise | Pinned and reviewed dependencies, reproducible releases, staged upgrades, independent review |
| Validator concentration and correlated failures | Public participation metrics, operator diversity analysis, simulations, transparent policy |
| RPC or explorer misinformation | Distinguish pending from committed data; verify against node proofs where available |

### 8.2 Security gates

- Write a threat model and consensus safety argument before enabling multi-node consensus.
- Use maintained, audited cryptographic libraries; no bespoke cryptographic primitives.
- Add unit, property-based, differential, fuzz, and fault-injection tests for critical modules.
- Review dependency maintenance, versions, licenses, and known advisories before adopting a framework.
- Separate validator signing material from wallet keys, RPC credentials, and host administration.
- Publish upgrade, incident response, vulnerability disclosure, and shutdown policies before inviting external participation.
- Do not deploy a public testnet or mainnet, create a real asset, or enable financial rewards as part of this design phase.

## 9. Open decisions and acceptance evidence

Record each decision in an ADR with alternatives, assumptions, threat implications, and a migration story:

1. Implementation language and supported platforms.
2. Whether to adopt an existing maintained framework or write a narrowly scoped application layer.
3. Canonical encoding, cryptographic hash, signature scheme, and address format.
4. Exact consensus protocol, voting-power policy, and formal safety/liveness assumptions.
5. Transaction size, block resource limits, timestamp bounds, and fee policy.
6. State commitment structure, persistence engine, snapshot format, and migration process.
7. Monetary policy, genesis rules, and governance scope.
8. RPC authentication, public access limits, and node operational requirements.

No decision becomes a production protocol guarantee until documented, reviewed, and supported by reproducible tests and compatibility requirements.

## 10. Implementation status

| Area | Status |
| --- | --- |
| Architecture and data models in this document | Conceptual proposal |
| Block, transaction, state-transition, and consensus code | Not implemented |
| Genesis configuration and chain parameters | Not defined |
| Native coin, balances, staking, rewards, or distribution | Not created or enabled |
| Node networking, RPC, storage, and indexer | Not implemented |
| Local prototype, testnet, or mainnet | Not running |

Continue with the [core implementation roadmap](core-implementation-roadmap.md). This document supplements, and does not replace, the [initial architecture overview](architecture.md), [validator network design](validator-network.md), [native coin proposal](native-coin.md), and [security-led roadmap](roadmap.md).
