#![forbid(unsafe_code)]

//! Experimental transaction-signature primitives. Not yet connected to chain state.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

const DOMAIN: &[u8] = b"BLACK-CHAIN-TRANSACTION-V1\0";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignedTransfer {
    pub chain_id: [u8; 32],
    pub sender: [u8; 32],
    pub recipient: String,
    pub amount: u64,
    pub nonce: u64,
    pub signature: [u8; 64],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransactionError {
    EmptyRecipient,
    ZeroAmount,
    WrongChain,
    InvalidPublicKey,
    InvalidSignature,
}

impl SignedTransfer {
    /// Sign a transfer using the sender's Ed25519 key.
    pub fn sign(
        chain_id: [u8; 32],
        recipient: String,
        amount: u64,
        nonce: u64,
        signing_key: &SigningKey,
    ) -> Result<Self, TransactionError> {
        validate_fields(&recipient, amount)?;
        let sender = signing_key.verifying_key().to_bytes();
        let message = signing_message(&chain_id, &sender, &recipient, amount, nonce);
        let signature = signing_key.sign(&message).to_bytes();
        Ok(Self {
            chain_id,
            sender,
            recipient,
            amount,
            nonce,
            signature,
        })
    }

    /// Verify chain binding, fields, sender key and Ed25519 signature.
    pub fn verify(&self, expected_chain_id: &[u8; 32]) -> Result<(), TransactionError> {
        if &self.chain_id != expected_chain_id {
            return Err(TransactionError::WrongChain);
        }
        validate_fields(&self.recipient, self.amount)?;
        let key = VerifyingKey::from_bytes(&self.sender)
            .map_err(|_| TransactionError::InvalidPublicKey)?;
        let signature = Signature::from_bytes(&self.signature);
        let message = signing_message(
            &self.chain_id,
            &self.sender,
            &self.recipient,
            self.amount,
            self.nonce,
        );
        key.verify_strict(&message, &signature)
            .map_err(|_| TransactionError::InvalidSignature)
    }
}

fn validate_fields(recipient: &str, amount: u64) -> Result<(), TransactionError> {
    if recipient.trim().is_empty() {
        return Err(TransactionError::EmptyRecipient);
    }
    if amount == 0 {
        return Err(TransactionError::ZeroAmount);
    }
    Ok(())
}

/// Fixed-width integers and length-prefixed UTF-8 avoid ambiguous encodings.
fn signing_message(
    chain_id: &[u8; 32],
    sender: &[u8; 32],
    recipient: &str,
    amount: u64,
    nonce: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(DOMAIN.len() + 32 + 32 + 8 + recipient.len() + 16);
    out.extend_from_slice(DOMAIN);
    out.extend_from_slice(chain_id);
    out.extend_from_slice(sender);
    out.extend_from_slice(&(recipient.len() as u64).to_le_bytes());
    out.extend_from_slice(recipient.as_bytes());
    out.extend_from_slice(&amount.to_le_bytes());
    out.extend_from_slice(&nonce.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    #[test]
    fn signs_and_verifies_transfer() {
        let transfer = SignedTransfer::sign([7; 32], "bob".into(), 25, 0, &key(3)).unwrap();
        assert_eq!(transfer.verify(&[7; 32]), Ok(()));
    }

    #[test]
    fn rejects_wrong_chain_and_tampering() {
        let transfer = SignedTransfer::sign([7; 32], "bob".into(), 25, 0, &key(3)).unwrap();
        assert_eq!(transfer.verify(&[8; 32]), Err(TransactionError::WrongChain));

        let mut changed = transfer;
        changed.amount = 26;
        assert_eq!(
            changed.verify(&[7; 32]),
            Err(TransactionError::InvalidSignature)
        );
    }

    #[test]
    fn rejects_signature_from_another_key() {
        let mut transfer = SignedTransfer::sign([7; 32], "bob".into(), 25, 0, &key(3)).unwrap();
        transfer.sender = key(4).verifying_key().to_bytes();
        assert_eq!(
            transfer.verify(&[7; 32]),
            Err(TransactionError::InvalidSignature)
        );
    }

    #[test]
    fn rejects_invalid_transfer_fields() {
        assert_eq!(
            SignedTransfer::sign([7; 32], " ".into(), 1, 0, &key(3)).unwrap_err(),
            TransactionError::EmptyRecipient
        );
        assert_eq!(
            SignedTransfer::sign([7; 32], "bob".into(), 0, 0, &key(3)).unwrap_err(),
            TransactionError::ZeroAmount
        );
    }

    #[test]
    fn nonce_is_covered_by_signature() {
        let mut transfer = SignedTransfer::sign([7; 32], "bob".into(), 25, 2, &key(3)).unwrap();
        transfer.nonce = 3;
        assert_eq!(
            transfer.verify(&[7; 32]),
            Err(TransactionError::InvalidSignature)
        );
    }
}
