use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::NTSTATUS;
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash,
    BCryptGetProperty, BCryptHashData, BCryptOpenAlgorithmProvider, BCRYPT_ALG_HANDLE,
    BCRYPT_HASH_HANDLE, BCRYPT_HASH_LENGTH, BCRYPT_OBJECT_LENGTH,
    BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, BCRYPT_SHA256_ALGORITHM,
};

use crate::error::{MurupError, Result};

const HASH_CHUNK_BYTES: usize = 64 * 1024;

struct BCryptAlgGuard(BCRYPT_ALG_HANDLE);

impl Drop for BCryptAlgGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: `self.0` was opened via `BCryptOpenAlgorithmProvider` and is closed once on drop.
            let _ = unsafe { BCryptCloseAlgorithmProvider(self.0, 0) };
            self.0 = BCRYPT_ALG_HANDLE::default();
        }
    }
}

/// Owns a `BCRYPT_HASH_HANDLE` and its backing object buffer.
/// Declaration order guarantees `handle` is destroyed BEFORE `_object_buf` is freed.
struct BCryptHashGuard {
    handle: BCRYPT_HASH_HANDLE,
    _object_buf: Vec<u8>,
}

impl Drop for BCryptHashGuard {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            // SAFETY: `self.handle` is valid and `_object_buf` remains allocated until after this call.
            let _ = unsafe { BCryptDestroyHash(self.handle) };
            self.handle = BCRYPT_HASH_HANDLE::default();
        }
    }
}

fn check_status(status: NTSTATUS, op: &'static str) -> Result<()> {
    if status.0 < 0 {
        return Err(MurupError::Update(format!(
            "{op} failed (NTSTATUS 0x{:08x})",
            status.0 as u32
        )));
    }
    Ok(())
}

fn query_u32_property(alg: &BCryptAlgGuard, prop: PCWSTR, op: &'static str) -> Result<u32> {
    let mut bytes = [0u8; 4];
    let mut result_len: u32 = 0;
    // SAFETY: `alg.0` is a valid algorithm handle, `prop` is static null-terminated UTF-16, and `bytes` is 4 writable bytes.
    let status = unsafe { BCryptGetProperty(alg.0, prop, Some(&mut bytes), &mut result_len, 0) };
    check_status(status, op)?;
    if result_len != 4 {
        return Err(MurupError::Update(format!(
            "{op} returned unexpected property size {result_len}"
        )));
    }
    Ok(u32::from_ne_bytes(bytes))
}

/// Computes the lowercase SHA-256 hex digest of `path` using Windows CNG (`bcrypt.dll`).
pub fn compute_sha256_hex(path: &Path) -> Result<String> {
    let mut raw_alg = BCRYPT_ALG_HANDLE::default();
    // SAFETY: `raw_alg` is a valid out-pointer and `BCRYPT_SHA256_ALGORITHM` is a static null-terminated UTF-16 constant.
    let status = unsafe {
        BCryptOpenAlgorithmProvider(
            &mut raw_alg,
            BCRYPT_SHA256_ALGORITHM,
            PCWSTR::null(),
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
    };
    check_status(status, "BCryptOpenAlgorithmProvider")?;
    let alg = BCryptAlgGuard(raw_alg);

    let obj_len = query_u32_property(&alg, BCRYPT_OBJECT_LENGTH, "BCryptGetProperty(ObjectLength)")?;
    let hash_len = query_u32_property(&alg, BCRYPT_HASH_LENGTH, "BCryptGetProperty(HashLength)")?;
    let mut object_buf = vec![0u8; obj_len as usize];
    let mut raw_hash = BCRYPT_HASH_HANDLE::default();

    // SAFETY: `alg.0` is valid, `raw_hash` is a valid out-pointer, and `object_buf` has `obj_len` bytes and moves into `BCryptHashGuard` keeping its heap pointer stable.
    let status = unsafe {
        BCryptCreateHash(alg.0, &mut raw_hash, Some(&mut object_buf), None, 0)
    };
    check_status(status, "BCryptCreateHash")?;
    let hash = BCryptHashGuard {
        handle: raw_hash,
        _object_buf: object_buf,
    };

    let mut file = File::open(path)?;
    let mut buf = vec![0u8; HASH_CHUNK_BYTES];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        // SAFETY: `hash.handle` is an active hash handle and `&buf[..n]` is a valid readable slice.
        let status = unsafe { BCryptHashData(hash.handle, &buf[..n], 0) };
        check_status(status, "BCryptHashData")?;
    }

    let mut digest = vec![0u8; hash_len as usize];
    // SAFETY: `hash.handle` is valid and `digest` has exact `hash_len` writable bytes.
    let status = unsafe { BCryptFinishHash(hash.handle, &mut digest, 0) };
    check_status(status, "BCryptFinishHash")?;

    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Verifies `path` against `expected_hex` (case-insensitive SHA-256).
pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<()> {
    let expected = expected_hex.trim();
    let actual = compute_sha256_hex(path)?;
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(MurupError::Update(format!(
            "SHA-256 mismatch: expected {expected}, got {actual}"
        )));
    }
    Ok(())
}

fn ensure_writable_dir(dir: &Path) -> Result<()> {
    let probe = dir.join(format!(".murup_write_probe_{}.tmp", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Err(MurupError::PermissionDenied(
            format!(
                "Cannot write update to '{}'; move Murup to a user-writable folder or run as administrator",
                dir.display()
            ),
        )),
        Err(e) => Err(MurupError::Io(e)),
    }
}

/// Atomically swaps the running executable with `temp_new_exe` via `.exe.old` backup + rollback.
/// Does NOT spawn the new process or exit; `main.rs` drops `SingleInstanceGuard` and relaunches.
pub fn apply_update(temp_new_exe: &Path) -> Result<PathBuf> {
    if !temp_new_exe.is_file() {
        return Err(MurupError::Update(format!(
            "staged update binary not found: {}",
            temp_new_exe.display()
        )));
    }
    let current_exe = std::env::current_exe()?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| MurupError::Update("failed resolving executable directory".into()))?;

    ensure_writable_dir(exe_dir)?;

    let backup_exe = current_exe.with_extension("exe.old");
    if backup_exe.exists() {
        if let Err(e) = fs::remove_file(&backup_exe) {
            if e.kind() == ErrorKind::PermissionDenied {
                return Err(MurupError::PermissionDenied(format!(
                    "Cannot replace backup executable '{}'",
                    backup_exe.display()
                )));
            }
            return Err(MurupError::Io(e));
        }
    }

    fs::rename(&current_exe, &backup_exe).map_err(|e| {
        if e.kind() == ErrorKind::PermissionDenied {
            MurupError::PermissionDenied(format!(
                "Cannot rename running executable '{}'",
                current_exe.display()
            ))
        } else {
            MurupError::Update(format!("failed moving current executable to backup: {e}"))
        }
    })?;

    if let Err(copy_err) = fs::copy(temp_new_exe, &current_exe) {
        let _ = fs::rename(&backup_exe, &current_exe);
        return Err(MurupError::Update(format!(
            "failed installing new executable (rolled back): {copy_err}"
        )));
    }

    let _ = fs::remove_file(temp_new_exe);
    Ok(current_exe)
}
