# NRM native coin specification

**Status:** Concept only — no token or coin has been created or issued  
**Network status:** No NRM mainnet, testnet, contract, sale, or distribution exists.

This document records naming conventions and decisions still required for a possible future native asset. It is not an offer, an investment recommendation, or a representation that an asset will be launched.

## Provisional identity

| Property | Proposal | Status |
| --- | --- | --- |
| Project name | NRM | Existing project name |
| Display name | NRM | Provisional |
| Ticker | NRM | Provisional; uniqueness and legal review required |
| Base denomination | `unrm` | Provisional placeholder |
| Display precision | 6 decimal places | Proposed for prototype discussion only |
| Supply model | Undecided | Requires economic analysis and public review |
| Issuance, allocation, and distribution | None | No tokens have been issued or allocated |
| Network identifier and genesis | None | Not defined |

The `unrm` denomination is a documentation convention only. It does not identify a live asset or smart contract.

## Parameters that must remain undecided

Before any network genesis or asset issuance, publish and review a complete specification covering:

- Supply rules, issuance schedule, and whether supply is capped.
- Fee denomination, fee calculation, and fee destinations.
- Validator bonding, rewards, unbonding, and any penalties.
- Governance authority and the process for changing monetary parameters.
- Genesis state, allocation methodology, and transparent distribution records.
- Applicable legal, tax, consumer-protection, and operational considerations.

No values for initial supply, market value, price, exchange listing, rewards, or allocation are established by this document. Do not market, sell, distribute, or represent NRM as an available financial asset.

## Safe prototype policy

Early development should use clearly labeled local-only or isolated test fixtures with valueless test units. Test balances must not be presented as redeemable, transferable to a public chain, or connected to real funds. Mainnet genesis and any asset creation require separate explicit project approval, public documentation, security review, and applicable compliance review; they are outside the scope of the initial repository structure.
