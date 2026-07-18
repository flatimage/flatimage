//! `fim-layer <overlay save | stack add|list | mount set|del|list|clear>` —
//! management of the image's layer stack and its mountpoints.

use crate::config::{Dir, FlatImage};
use crate::internal::fs::Fs;
use crate::internal::hash::Sha256;
use crate::internal::report::Report;
use crate::layer::frames::Frames;
use crate::layer::save::Save;
use crate::parser::flags::{Flags, Spec};
use crate::parser::interface::CmdLayer;
use crate::parser::tokens::Tokens;
use crate::reserved::layer_kinds::{Entry, LayerKind};
use crate::reserved::Store;
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

impl CmdLayer {
  /// Grammar: the sub-resource (`overlay`/`stack`/`mount`), its verb, and
  /// the verb's flags/positionals.
  pub(in crate::parser) fn parse(tokens: &mut Tokens) -> Result<CmdLayer> {
    let sub = tokens
      .pop("Missing sub-resource for 'fim-layer' (overlay,stack,mount)")?
      .to_lowercase();
    let cmd = match sub.as_str() {
      "overlay" => {
        let verb = tokens
          .pop("Missing verb for 'fim-layer overlay' (save)")?
          .to_lowercase();
        match verb.as_str() {
          "save" => {
            let rest = tokens.slice();
            let flags = Flags::parse(&rest, &[Spec::string("--from"), Spec::string("--to")])
              .context("Failed to parse flags for 'fim-layer overlay save'")?;
            let pos = flags.positionals().to_vec();
            ensure!(
              pos.is_empty(),
              "Trailing positional arguments for 'fim-layer overlay save': {}",
              Tokens::fmt(&pos)
            );
            let path_from = match flags.has("--from") {
              true => Some(PathBuf::from(flags.value("--from")?)),
              false => None,
            };
            let path_to = match flags.has("--to") {
              true => Some(PathBuf::from(flags.value("--to")?)),
              false => None,
            };
            tokens.clear();
            CmdLayer::OverlaySave { path_from, path_to }
          }
          "none" => bail!("Invalid fim-layer overlay verb"),
          other => return Err(Tokens::enum_miss("Invalid fim-layer overlay verb", other)),
        }
      }
      "stack" => {
        let verb = tokens
          .pop("Missing verb for 'fim-layer stack' (add,list)")?
          .to_lowercase();
        match verb.as_str() {
          "add" => {
            let rest = tokens.slice();
            let flags = Flags::parse(&rest, &[Spec::string("--mount")])
              .context("Failed to parse flags for 'fim-layer stack add'")?;
            let pos = flags.positionals().to_vec();
            ensure!(pos.len() == 1, "Expected exactly one path for 'fim-layer stack add' (/path/to/file.layer)");
            let mount = match flags.has("--mount") {
              true => {
                let p = PathBuf::from(flags.value("--mount")?);
                ensure!(p.is_absolute(), "Mountpoint must be an absolute path, got '{}'", p.display());
                Some(p)
              }
              false => None,
            };
            tokens.clear();
            CmdLayer::StackAdd {
              path: PathBuf::from(&pos[0]),
              mount,
            }
          }
          "list" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-layer stack list: {}", Tokens::fmt(&pos));
            tokens.clear();
            CmdLayer::StackList { format }
          }
          "none" => bail!("Invalid fim-layer stack verb"),
          other => return Err(Tokens::enum_miss("Invalid fim-layer stack verb", other)),
        }
      }
      "mount" => {
        let verb = tokens
          .pop("Missing verb for 'fim-layer mount' (set,del,list,clear)")?
          .to_lowercase();
        match verb.as_str() {
          "set" => {
            let hash = tokens.pop("Missing hash for 'mount set' (<hash> <path>)")?;
            let dst = PathBuf::from(tokens.pop("Missing path for 'mount set' (<hash> <path>)")?);
            ensure!(dst.is_absolute(), "Mountpoint must be an absolute path, got '{}'", dst.display());
            CmdLayer::MountSet { hash, dst }
          }
          "del" => {
            let hash = tokens.pop("Missing hash for 'mount del' (<hash>)")?;
            CmdLayer::MountDel { hash }
          }
          "list" => {
            let (format, pos) = tokens.format()?;
            ensure!(pos.is_empty(), "Trailing arguments for fim-layer mount list: {}", Tokens::fmt(&pos));
            tokens.clear();
            CmdLayer::MountList { format }
          }
          "clear" => CmdLayer::MountClear,
          "none" => bail!("Invalid fim-layer mount verb"),
          other => return Err(Tokens::enum_miss("Invalid fim-layer mount verb", other)),
        }
      }
      "none" => bail!("Invalid fim-layer sub-resource"),
      other => return Err(Tokens::enum_miss("Invalid fim-layer sub-resource", other)),
    };
    tokens.ensure_empty("fim-layer")?;
    Ok(cmd)
  }

  /// Save the overlay upper as a layer, append/list the appended stack, or
  /// view/manage per-layer mountpoints through `Report`.
  pub fn run(self, fim: &FlatImage) -> Result<i32> {
    let store = Store::new(&fim.paths.bin.path_bin_self);
    match self {
      CmdLayer::OverlaySave { path_from, path_to } => {
        let path_to = path_to.map(|p| destination_to(&p, &fim.paths.dir)).transpose()?;
        // A save that appends into the binary is recorded on the
        // layer ledger inside `Save::run`.
        Save::new(fim)
          .run(path_from.as_deref(), path_to.as_deref())
          .context("Failed to save overlay")?;
      }
      CmdLayer::StackAdd { path, mount } => {
        let (offset, size) = Frames::append(&fim.paths.bin.path_bin_self, &path).context("Failed to add layer")?;
        log::debug!("Included novel layer from file '{}'", path.display());
        let digest = Sha256::hex_of_slice(&fim.paths.bin.path_bin_self, offset, size).context("Failed to add layer")?;
        store
          .layers()
          .upsert(Entry {
            hash: digest,
            offset,
            size,
            kind: LayerKind::Included,
            dst: mount,
          })
          .context("Failed to add layer")?;
      }
      CmdLayer::StackList { format } => {
        // Layers are annotated at configuration time; read kind + dst
        // off them, and the content hash off the matching ledger entry.
        let entries = store.layers().read().context("Failed to list layers")?;
        let records: Vec<Value> = fim
          .config
          .fuse
          .layers
          .as_slice()
          .iter()
          .enumerate()
          .map(|(i, l)| {
            json!({
                "index": i,
                "hash": entries
                    .iter()
                    .find(|e| e.offset == l.offset && e.size == l.size)
                    .map(|e| e.hash.clone())
                    .unwrap_or_default(),
                "offset": l.offset,
                "size": l.size,
                "path": l.path.to_string_lossy(),
                "kind": l.kind.to_string(),
                "dst": l.mount.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            })
          })
          .collect();
        Report::show("layer.stack.list", &json!(records), format)?;
      }
      CmdLayer::MountSet { hash, dst } => {
        match store
          .layers()
          .read()
          .context("Failed to set layer mountpoint")?
          .into_iter()
          .find(|e| e.hash == hash)
        {
          Some(entry) => {
            ensure!(
              entry.kind == LayerKind::Included,
              "Only externally-included layers can be mounted; that layer is committed"
            );
            store
              .layers()
              .upsert(Entry {
                dst: Some(dst),
                ..entry
              })
              .context("Failed to set layer mountpoint")?;
          }
          // An unregistered hash records a mountpoint for an external
          // layer: no bytes are appended here, so it carries no
          // (offset,size); the launch supplies it via FIM_LAYERS and
          // `annotate` binds this dst to it by content hash.
          None => store
            .layers()
            .upsert(Entry {
              hash,
              offset: 0,
              size: 0,
              kind: LayerKind::Included,
              dst: Some(dst),
            })
            .context("Failed to set layer mountpoint")?,
        }
      }
      CmdLayer::MountDel { hash } => store
        .layers()
        .unmount(&hash)
        .context("Failed to delete layer mountpoint")?,
      CmdLayer::MountClear => store
        .layers()
        .clear_mounts()
        .context("Failed to clear layer mountpoints")?,
      CmdLayer::MountList { format } => {
        let records: Vec<Value> = store
          .layers()
          .read()
          .context("Failed to list layer mountpoints")?
          .into_iter()
          .filter_map(|e| {
            let Entry { hash, dst, .. } = e;
            dst.map(|dst| json!({ "hash": hash, "dst": dst.to_string_lossy() }))
          })
          .collect();
        Report::show("layer.mount.list", &json!(records), format)?;
      }
    }
    Ok(0)
  }
}

/// Resolve a `--to` value. A leading `@` names a runtime location — only
/// `@layers`, the managed layers directory, created if absent — and any other
/// leading-`@` token is refused. Everything else is a literal path.
fn destination_to(raw: &Path, dir: &Dir) -> Result<PathBuf> {
  let Some(name) = raw.to_str().and_then(|s| s.strip_prefix('@')) else {
    return Ok(raw.to_path_buf());
  };
  match name {
    "layers" => Fs::create_directories(&dir.path_dir_host_data_layers),
    other => bail!("Unknown '--to' directive '@{other}' (known: @layers)"),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A `Dir` whose managed layers path is under a fresh temp directory.
  fn dir(name: &str) -> (Dir, PathBuf) {
    let root = std::env::temp_dir().join(format!("fim-dest-{}-{name}", std::process::id()));
    let dir = Dir::from_parts(&root.join("app.flatimage"), Some(root.clone())).unwrap();
    (dir, root)
  }

  #[test]
  fn at_layers_resolves_to_the_managed_dir_and_creates_it() {
    let (d, root) = dir("layers");
    let resolved = destination_to(Path::new("@layers"), &d).unwrap();
    assert_eq!(resolved, d.path_dir_host_data_layers);
    assert!(resolved.is_dir());
    let _ = std::fs::remove_dir_all(&root);
  }

  #[test]
  fn a_literal_path_passes_through() {
    let (d, _root) = dir("literal");
    assert_eq!(destination_to(Path::new("./out.layer"), &d).unwrap(), PathBuf::from("./out.layer"));
  }

  #[test]
  fn an_at_that_is_not_the_first_character_is_a_literal_path() {
    let (d, _root) = dir("mid-at");
    assert_eq!(destination_to(Path::new("./a@b.layer"), &d).unwrap(), PathBuf::from("./a@b.layer"));
  }

  #[test]
  fn an_unknown_directive_is_refused() {
    let (d, _root) = dir("bogus");
    let err = destination_to(Path::new("@bogus"), &d).unwrap_err();
    assert!(err.to_string().contains("Unknown '--to' directive '@bogus'"), "got: {err}");
  }
}
