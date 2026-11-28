use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, OsRng, rand_core::RngCore},
};

use rsa::sha2::Sha256;
use rsa::{Generate, PrivateKey, PublicKey};
use serde::{Deserialize, Serialize};
use std::error::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub encrypted_key: String,
    pub nonce: String,
    pub ciphertext: String,
}

pub fn generate_rsa_keypair() -> Result<(PrivateKey, PublicKey), Box<dyn Error>> {
    let private_key = PrivateKey::generate();
    let public_key = private_key.to_public_key();

    Ok((private_key, public_key))
}

pub fn encrypt_for_recipient(
    public_key: &PublicKey,
    plaintext: &[u8],
) -> Result<EncryptedEnvelope, Box<dyn Error>> {
    let mut aes_key = [0u8; 32];
    OsRng.fill_bytes(&mut aes_key);

    let cipher = Aes256Gcm::new_from_slice(&aes_key).map_err(|_| "Invalid AES key")?;

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);

    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| "AES encryption failed")?;

    let encrypted_key = public_key.oaep_encrypt::<Sha256>(&aes_key)?;

    Ok(EncryptedEnvelope {
        encrypted_key: hex::encode(encrypted_key),
        nonce: hex::encode(nonce_bytes),
        ciphertext: hex::encode(ciphertext),
    })
}

pub fn decrypt_for_recipient(
    private_key: &PrivateKey,
    envelope: &EncryptedEnvelope,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let encrypted_key = hex::decode(&envelope.encrypted_key)?;
    let nonce_bytes = hex::decode(&envelope.nonce)?;
    let ciphertext = hex::decode(&envelope.ciphertext)?;

    if nonce_bytes.len() != 12 {
        return Err("Invalid nonce length".into());
    }

    let aes_key = private_key.oaep_decrypt::<Sha256>(&encrypted_key)?;

    if aes_key.len() != 32 {
        return Err("Invalid decrypted AES key".into());
    }

    let cipher = Aes256Gcm::new_from_slice(&aes_key).map_err(|_| "Invalid AES key")?;

    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| "Decryption or authentication failed")?;

    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2ee_encryption_and_decryption_work() {
        let (private_key, public_key) = generate_rsa_keypair().unwrap();

        let original = b"Confidential message";

        let envelope = encrypt_for_recipient(&public_key, original).unwrap();

        let decrypted = decrypt_for_recipient(&private_key, &envelope).unwrap();

        assert_eq!(original.to_vec(), decrypted);
    }

    #[test]
    fn modified_ciphertext_is_rejected() {
        let (private_key, public_key) = generate_rsa_keypair().unwrap();

        let mut envelope = encrypt_for_recipient(&public_key, b"Secret message").unwrap();

        let mut ciphertext = hex::decode(&envelope.ciphertext).unwrap();

        ciphertext[0] ^= 1;
        envelope.ciphertext = hex::encode(ciphertext);

        assert!(decrypt_for_recipient(&private_key, &envelope).is_err());
    }

    #[test]
    fn encrypted_envelope_does_not_contain_plaintext() {
        let (_, public_key) = generate_rsa_keypair().unwrap();

        let message = "Confidential message";

        let envelope = encrypt_for_recipient(&public_key, message.as_bytes()).unwrap();

        let json = serde_json::to_string(&envelope).unwrap();

        assert!(!json.contains(message));
    }

    #[test]
    fn wrong_private_key_is_rejected() {
        let (_, public_key) = generate_rsa_keypair().unwrap();

        let (wrong_private_key, _) = generate_rsa_keypair().unwrap();

        let envelope = encrypt_for_recipient(&public_key, b"Secret message").unwrap();

        assert!(decrypt_for_recipient(&wrong_private_key, &envelope).is_err());
    }
}
