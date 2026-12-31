# NRM wallet

Reserved workspace for a future non-custodial wallet client. This folder contains no wallet implementation, account generation, signing, or connection to an NRM network.

## Initial scope

- Start with a threat model and supported-platform decision.
- Keep private keys local to the user; never send seed phrases or signing material to a server.
- Separate address display, transaction review, signing, and network submission.
- Show chain identity and transaction details clearly; fail closed on unknown networks or malformed data.
- Plan accessibility, recovery UX, secure update distribution, and independent review before handling real assets.

Use only mock data or valueless local test fixtures until the protocol and wallet security model are reviewed. No real NRM asset exists.
