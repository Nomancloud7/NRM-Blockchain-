#![forbid(unsafe_code)]

//! Chain-bound peer identity proofs. Callers must supply fresh, unpredictable
//! nonces from a cryptographically secure random source and persist peer keys
//! according to their own trust policy. This crate does not encrypt transport.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use std::collections::{HashSet, VecDeque};

const DOMAIN: &[u8] = b"NRM-P2P-IDENTITY-PROOF-v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProofRole {
    Initiator,
    Responder,
}

impl ProofRole {
    fn tag(self) -> u8 {
        match self {
            Self::Initiator => 0,
            Self::Responder => 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerChallenge {
    pub chain_id: [u8; 32],
    pub protocol_version: u16,
    pub initiator_nonce: [u8; 32],
    pub responder_nonce: [u8; 32],
    pub initiator_key: [u8; 32],
    pub responder_key: [u8; 32],
}

impl PeerChallenge {
    fn transcript(&self, role: ProofRole) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(160);
        bytes.extend_from_slice(DOMAIN);
        bytes.extend_from_slice(&self.chain_id);
        bytes.extend_from_slice(&self.protocol_version.to_be_bytes());
        bytes.extend_from_slice(&self.initiator_nonce);
        bytes.extend_from_slice(&self.responder_nonce);
        bytes.extend_from_slice(&self.initiator_key);
        bytes.extend_from_slice(&self.responder_key);
        bytes.push(role.tag());
        bytes
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeerProof(pub [u8; 64]);

#[derive(Debug, Eq, PartialEq)]
pub enum AuthError {
    WrongIdentity,
    InvalidPublicKey,
    InvalidSignature,
    Replay,
    ZeroReplayCapacity,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongIdentity => write!(f, "identity does not match challenge role"),
            Self::InvalidPublicKey => write!(f, "invalid Ed25519 public key"),
            Self::InvalidSignature => write!(f, "peer identity proof is invalid"),
            Self::Replay => write!(f, "peer challenge has already been used"),
            Self::ZeroReplayCapacity => write!(f, "replay guard capacity must be non-zero"),
        }
    }
}

impl std::error::Error for AuthError {}

/// A peer identity derived from a 32-byte secret seed.
///
/// The seed must be generated and stored by the caller using a secure OS-backed
/// cryptographic random source. Do not use hard-coded or low-entropy seeds.
pub struct PeerIdentity {
    signing_key: SigningKey,
}

impl PeerIdentity {
    pub fn from_secret(seed: [u8; 32]) -> Self {
        Self {\n            signing_key: SigningKey::from_bytes(&seed),\n        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    pub fn prove(\n        &self,\n        challenge: &PeerChallenge,\n        role: ProofRole,\n    ) -> Result<PeerProof, AuthError> {
        let expected = match role {
            ProofRole::Initiator => challenge.initiator_key,
            ProofRole::Responder => challenge.responder_key,
        };
        if self.public_key() != expected {
            return Err(AuthError::WrongIdentity);
        }
        let signature = self.signing_key.sign(&challenge.transcript(role));
        Ok(PeerProof(signature.to_bytes()))
    }
}

/// Verify a proof against the exact expected identity, chain, version and
/// challenge. The caller must ensure both nonces are fresh and unpredictable.
pub fn verify_proof(
    challenge: &PeerChallenge,
    role: ProofRole,
    expected_chain_id: [u8; 32],
    expected_protocol_version: u16,
    proof: &PeerProof,
) -> Result<(), AuthError> {
    if challenge.chain_id != expected_chain_id
        || challenge.protocol_version != expected_protocol_version
    {
        return Err(AuthError::InvalidSignature);
    }
    let key_bytes = match role {
        ProofRole::Initiator => challenge.initiator_key,
        ProofRole::Responder => challenge.responder_key,
    };
    let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| AuthError::InvalidPublicKey)?;
    let signature = Signature::from_bytes(&proof.0);
    key.verify(&challenge.transcript(role), &signature)
        .map_err(|_| AuthError::InvalidSignature)
}

/// Bounded in-memory replay guard for challenge nonce pairs.
///
/// A process restart clears this cache; production callers must combine fresh
/// random nonces with an appropriate persistent/session-level replay policy.
pub struct ReplayGuard {
    capacity: usize,
    seen: HashSet<([u8; 32], [u8; 32])>,
    order: VecDeque<([u8; 32], [u8; 32])>,
}

impl ReplayGuard {
    pub fn new(capacity: usize) -> Result<Self, AuthError> {
        if capacity == 0 {
            return Err(AuthError::ZeroReplayCapacity);
        }
        Ok(Self {\n            capacity,\n            seen: HashSet::new(),\n            order: VecDeque::new(),\n        })
    }

    /// Returns Replay if this exact nonce pair was already accepted.
    pub fn accept_once(
        &mut self,
        initiator_nonce: [u8; 32],
        responder_nonce: [u8; 32],
    ) -> Result<(), AuthError> {
        let pair = (initiator_nonce, responder_nonce);
        if !self.seen.insert(pair) {
            return Err(AuthError::Replay);
        }
        self.order.push_back(pair);
        if self.order.len() > self.capacity {
            if let Some(expired) = self.order.pop_front() {
                self.seen.remove(&expired);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn challenge(a: &PeerIdentity, b: &PeerIdentity) -> PeerChallenge {
        PeerChallenge {
            chain_id: [7; 32],
            protocol_version: 1,
            initiator_nonce: [11; 32],
            responder_nonce: [22; 32],
            initiator_key: a.public_key(),
            responder_key: b.public_key(),
        }
    }

    #[test]
    fn both_peers_prove_their_bound_identities() {
        let a = PeerIdentity::from_secret([1; 32]);
        let b = PeerIdentity::from_secret([2; 32]);
        let c = challenge(&a, &b);
        let pa = a.prove(&c, ProofRole::Initiator).unwrap();
        let pb = b.prove(&c, ProofRole::Responder).unwrap();
        assert_eq!(\n            verify_proof(&c, ProofRole::Initiator, [7; 32], 1, &pa),\n            Ok(())\n        );
        assert_eq!(\n            verify_proof(&c, ProofRole::Responder, [7; 32], 1, &pb),\n            Ok(())\n        );
    }

    #[test]
    fn rejects_wrong_identity_and_role_reflection() {
        let a = PeerIdentity::from_secret([1; 32]);
        let b = PeerIdentity::from_secret([2; 32]);
        let impostor = PeerIdentity::from_secret([3; 32]);
        let c = challenge(&a, &b);
        assert_eq!(\n            impostor.prove(&c, ProofRole::Initiator),\n            Err(AuthError::WrongIdentity)\n        );
        let proof = a.prove(&c, ProofRole::Initiator).unwrap();
        assert_eq!(\n            verify_proof(&c, ProofRole::Responder, [7; 32], 1, &proof),\n            Err(AuthError::InvalidSignature)\n        );
    }

    #[test]
    fn rejects_wrong_chain_and_protocol() {
        let a = PeerIdentity::from_secret([1; 32]);
        let b = PeerIdentity::from_secret([2; 32]);
        let c = challenge(&a, &b);
        let proof = a.prove(&c, ProofRole::Initiator).unwrap();
        assert_eq!(\n            verify_proof(&c, ProofRole::Initiator, [8; 32], 1, &proof),\n            Err(AuthError::InvalidSignature)\n        );
        assert_eq!(\n            verify_proof(&c, ProofRole::Initiator, [7; 32], 2, &proof),\n            Err(AuthError::InvalidSignature)\n        );
    }

    #[test]
    fn rejects_tampered_nonces_and_keys() {
        let a = PeerIdentity::from_secret([1; 32]);
        let b = PeerIdentity::from_secret([2; 32]);
        let c = challenge(&a, &b);
        let proof = a.prove(&c, ProofRole::Initiator).unwrap();
        let mut changed = c.clone();
        changed.responder_nonce[0] ^= 1;
        assert_eq!(\n            verify_proof(&changed, ProofRole::Initiator, [7; 32], 1, &proof),\n            Err(AuthError::InvalidSignature)\n        );
        changed = c.clone();
        changed.responder_key[0] ^= 1;
        assert_eq!(verify_proof(&changed, ProofRole::Initiator, [7; 32], 1, &proof), Err(AuthError::InvalidSignature));
    }

    #[test]
    fn replay_guard_rejects_reuse_and_evicts_old_entries() {
        let mut guard = ReplayGuard::new(1).unwrap();
        assert_eq!(guard.accept_once([1; 32], [2; 32]), Ok(()));
        assert_eq!(guard.accept_once([1; 32], [2; 32]), Err(AuthError::Replay));
        assert_eq!(guard.accept_once([3; 32], [4; 32]), Ok(()));
        assert_eq!(guard.accept_once([1; 32], [2; 32]), Ok(()));
    }

    #[test]
    fn rejects_zero_replay_capacity() {
        assert_eq!(\n            ReplayGuard::new(0).err(),\n            Some(AuthError::ZeroReplayCapacity)\n        );
    }
}
