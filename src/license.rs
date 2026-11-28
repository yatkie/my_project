use rsa::{PublicKey, pkcs8::DecodePublicKey, sha2::Sha256};
use std::{fs, path::Path};

pub fn verify_license(
    license_path: &Path,
    signature_path: &Path,
    public_key_path: &Path,
) -> Result<bool, Box<dyn std::error::Error>> {
    let license = fs::read(license_path)?;
    let signature = fs::read(signature_path)?;
    let public_key_pem = fs::read_to_string(public_key_path)?;

    let public_key = PublicKey::from_public_key_pem(&public_key_pem)?;

    Ok(public_key
        .pss_verify::<Sha256>(&license, &signature)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_license_is_valid() {
        let result = verify_license(
            Path::new("license.json"),
            Path::new("license.sig"),
            Path::new("keys/public_key.pem"),
        );

        assert!(result.unwrap());
    }

    #[test]
    fn modified_license_is_rejected() {
        let mut license = fs::read("license.json").unwrap();
        license.push(b' ');

        let path =
            std::env::temp_dir().join(format!("modified_license_{}.json", std::process::id()));

        fs::write(&path, license).unwrap();

        let result = verify_license(
            &path,
            Path::new("license.sig"),
            Path::new("keys/public_key.pem"),
        );

        fs::remove_file(&path).unwrap();

        assert!(!result.unwrap());
    }
}
