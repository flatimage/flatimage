//! Generic bitfield over the reserved region — shared by permissions, options,
//! unshare, and capsules. Each field module provides an enum implementing
//! [`Flag`] plus its [`FieldLabels`]; the [`Store`](super::store::Store) binds
//! the enum to its [`Region`].
//!
//! `all`/`none` are enum entries, so they parse like any other token; `Field`
//! validates them on every mutation: a set containing `none` is rejected with
//! the entity's label, and `all` combined with other flags is rejected. `all`
//! alone expands to every real flag in the verb's direction, so `add all` and
//! `set all` enable everything while `del all` disables everything.

use anyhow::{ensure, Result};
use std::collections::BTreeSet;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use strum::IntoEnumIterator;

use super::Region;

/// How a flag participates in the field: a real name-keyed bit, or one of the
/// two CLI sentinels that [`Field`] validates instead of storing.
pub enum Role {
  All,
  None,
  Bit(u64),
}

/// A reserved-space flag: maps to a fixed (name-keyed) bit and round-trips as a
/// lower-case token. Bit positions are assigned explicitly per enum, never
/// derived from declaration order.
pub trait Flag: Copy + Eq + std::fmt::Display + IntoEnumIterator {
  fn role(self) -> Role;
}

/// Error texts a [`Field`] uses when validating the `all`/`none` sentinels —
/// worded per entity (e.g. permissions: `Invalid permission 'NONE'` /
/// `Permission 'all' should not be used with others`).
pub struct FieldLabels {
  pub none_err: &'static str,
  pub all_err: &'static str,
}

/// A bitfield stored at a fixed region of the reserved space.
pub struct Field<F: Flag> {
  path: PathBuf,
  region: Region,
  labels: FieldLabels,
  _marker: PhantomData<F>,
}

impl<F: Flag> Field<F> {
  pub(in crate::reserved) fn new(path: &Path, region: Region, labels: FieldLabels) -> Self {
    Field {
      path: path.to_path_buf(),
      region,
      labels,
      _marker: PhantomData,
    }
  }

  fn read_bits(&self) -> Result<u64> {
    let bytes = self.region.read_bytes(&self.path)?;
    let mut padded = [0u8; 8];
    padded[..bytes.len()].copy_from_slice(&bytes);
    Ok(u64::from_le_bytes(padded))
  }

  fn write_bits(&self, bits: u64) -> Result<()> {
    let len = self.region.len() as usize;
    self.region.write_bytes(&self.path, &bits.to_le_bytes()[..len])
  }

  /// Validate the sentinels, then apply `flags` onto `current` (`enable`
  /// sets bits, otherwise clears them). Clearing a flag that is not set is an
  /// error, and the field is left untouched.
  fn apply(&self, flags: &BTreeSet<F>, current: u64, enable: bool) -> Result<()> {
    ensure!(!flags.iter().any(|f| matches!(f.role(), Role::None)), "{}", self.labels.none_err);
    if flags.iter().any(|f| matches!(f.role(), Role::All)) {
      ensure!(flags.len() <= 1, "{}", self.labels.all_err);
      return self.set_all(enable);
    }
    if !enable {
      for f in flags {
        if let Role::Bit(bit) = f.role() {
          ensure!(current & bit != 0, "cannot delete '{f}': not set");
        }
      }
    }
    let bits = flags
      .iter()
      .filter_map(|f| match f.role() {
        Role::Bit(bit) => Some(bit),
        _ => Option::None,
      })
      .fold(current, |acc, bit| if enable { acc | bit } else { acc & !bit });
    self.write_bits(bits)
  }

  /// Replace the field with exactly `flags`.
  pub fn set(&self, flags: &BTreeSet<F>) -> Result<()> {
    self.apply(flags, 0, true)
  }

  /// Enable `flags` on top of the current value.
  pub fn add(&self, flags: &BTreeSet<F>) -> Result<()> {
    let current = self.read_bits()?;
    self.apply(flags, current, true)
  }

  /// Disable `flags` from the current value; a flag that is not set is an
  /// error.
  pub fn del(&self, flags: &BTreeSet<F>) -> Result<()> {
    let current = self.read_bits()?;
    self.apply(flags, current, false)
  }

  /// Enable (or disable) every real flag; the sentinels carry no bits.
  pub fn set_all(&self, value: bool) -> Result<()> {
    let bits = if value {
      F::iter()
        .filter_map(|f| match f.role() {
          Role::Bit(bit) => Some(bit),
          _ => Option::None,
        })
        .fold(0, |acc, bit| acc | bit)
    } else {
      0
    };
    self.write_bits(bits)
  }

  /// Reset the field to zero.
  pub fn clear(&self) -> Result<()> {
    self.write_bits(0)
  }

  /// Whether `flag` is currently set (always `Ok(false)` for the
  /// `all`/`none` sentinels, which carry no bits).
  pub fn contains(&self, flag: F) -> Result<bool> {
    Ok(match flag.role() {
      Role::Bit(bit) => self.read_bits()? & bit != 0,
      _ => false,
    })
  }

  /// The enabled flags as their lower-case tokens (sorted); sentinels never
  /// appear.
  pub fn to_strings(&self) -> Result<BTreeSet<String>> {
    let bits = self.read_bits()?;
    Ok(
      F::iter()
        .filter(|f| match f.role() {
          Role::Bit(bit) => bits & bit != 0,
          _ => false,
        })
        .map(|f| f.to_string())
        .collect(),
    )
  }
}

#[cfg(test)]
mod tests {
  use crate::reserved::permissions::Permission;
  use crate::reserved::store::Store;
  use std::collections::BTreeSet;
  use std::path::PathBuf;

  // A standalone 8-byte file stands in for the permissions region: the test
  // binary's FIM_RESERVED_OFFSET section holds the unpatched 0, so the
  // 8-byte field at offset 0 reads/writes the file head directly.
  fn field_file(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("fim-bitfield-{}-{}", std::process::id(), name));
    std::fs::write(&path, [0u8; 8]).expect("create bitfield backing file");
    path
  }

  fn set_of(perms: &[Permission]) -> BTreeSet<Permission> {
    perms.iter().copied().collect()
  }

  #[test]
  fn none_is_rejected_with_the_entity_label() {
    let path = field_file("none");
    let field = Store::new(&path).permissions();
    let err = field.add(&set_of(&[Permission::None])).unwrap_err();
    assert_eq!(err.to_string(), "Invalid permission 'NONE'");
    let _ = std::fs::remove_file(&path);
  }

  #[test]
  fn all_with_others_is_rejected() {
    let path = field_file("all-others");
    let field = Store::new(&path).permissions();
    let err = field.set(&set_of(&[Permission::All, Permission::Network])).unwrap_err();
    assert_eq!(err.to_string(), "Permission 'all' should not be used with others");
    let _ = std::fs::remove_file(&path);
  }

  #[test]
  fn all_alone_enables_every_real_flag() {
    let path = field_file("all-alone");
    let field = Store::new(&path).permissions();
    field.set(&set_of(&[Permission::All])).unwrap();
    assert_eq!(field.to_strings().unwrap().len(), 15);
    let _ = std::fs::remove_file(&path);
  }

  #[test]
  fn del_all_disables_everything() {
    // ALL expands in the verb's direction, so `del all` clears every flag
    // that `add all` had set.
    let path = field_file("del-all");
    let field = Store::new(&path).permissions();
    field.set(&set_of(&[Permission::All])).unwrap();
    field.del(&set_of(&[Permission::All])).unwrap();
    assert!(field.to_strings().unwrap().is_empty());
    let _ = std::fs::remove_file(&path);
  }

  #[test]
  fn sentinels_never_appear_in_output_or_contains() {
    let path = field_file("sentinels");
    let field = Store::new(&path).permissions();
    field.set(&set_of(&[Permission::All])).unwrap();
    let strings = field.to_strings().unwrap();
    assert!(!strings.contains("all") && !strings.contains("none"));
    assert!(!field.contains(Permission::All).unwrap());
    assert!(!field.contains(Permission::None).unwrap());
    assert!(field.contains(Permission::Home).unwrap());
    let _ = std::fs::remove_file(&path);
  }
}
