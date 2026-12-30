//! Current-user DPAPI storage, separate from the official Hex data folder.

use std::io::Read;
use std::path::PathBuf;


use zeroize::Zeroizing;

fn path() -> Result<PathBuf, String> {
    crate::app_paths::data_dir()
        .map(|root| root.join("itech-voice").join("google-service-account.dpapi"))
        .ok_or_else(|| "The user data folder is unavailable".into())
}

pub(super) fn present() -> bool {
    path().is_ok_and(|path| path.is_file())
}

pub(super) fn save(secret: &[u8]) -> Result<(), String> {
    let path = path()?;
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err("The Google credential store must not be a symbolic link".into());
    }
    let protected = itech_google_speech::protected_store::protect(secret)?;
    crate::app_paths::create_private_dir(path.parent().ok_or("Credential folder is unavailable")?)
        .map_err(|_| "Could not create the Google credential folder")?;
    crate::durable::write_private(&path, &protected)
        .map_err(|_| "Could not save protected Google credentials".into())
}

pub(super) fn load() -> Result<Zeroizing<Vec<u8>>, String> {
    let path = path()?;
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink()) {
        return Err("The Google credential store must not be a symbolic link".into());
    }
    let file = std::fs::File::open(path).map_err(|_| "Import Google credentials first")?;
    let mut encrypted = Vec::new();
    file.take(65_537).read_to_end(&mut encrypted).map_err(|_| "Could not read protected Google credentials")?;
    if encrypted.len() > 65_536 {
        return Err("Protected Google credential file is too large".into());
    }
    let secret = Zeroizing::new(itech_google_speech::protected_store::unprotect(&encrypted)?);
    if secret.len() > 32 * 1024 {
        return Err("Google credential document is too large".into());
    }
    Ok(secret)
}

