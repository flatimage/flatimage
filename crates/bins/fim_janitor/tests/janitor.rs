use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

// A real on-disk tree for one test, removed on drop.
struct Tree {
  root: PathBuf,
}

impl Tree {
  fn new(tag: &str) -> Tree {
    let root = std::env::temp_dir().join(format!("fim-janitor-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    Tree { root }
  }

  // The work directory as a run leaves it: the pid dir with the
  // kernel's mode-0 `work` subdir inside.
  fn workdir(&self) -> PathBuf {
    let work = self.root.join("work-pid");
    let inner = work.join("work");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000)).unwrap();
    work
  }
}

impl Drop for Tree {
  fn drop(&mut self) {
    let _ = fim::internal::fs::Fs::remove_directories(&self.root);
  }
}

fn spawn_janitor(tree: &Tree, parent_pid: u32, workdir: &PathBuf) -> Child {
  Command::new(env!("CARGO_BIN_EXE_fim_janitor"))
    .arg(parent_pid.to_string())
    .arg(tree.root.join("janitor.log"))
    .arg(workdir)
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .unwrap()
}

// Abnormal path: the parent dies without SIGTERM (crash, kill); the
// janitor detects the death and removes the work directory.
#[test]
fn removes_the_workdir_after_the_parent_dies() {
  let tree = Tree::new("parent-death");
  let workdir = tree.workdir();
  let mut parent = Command::new("sleep").arg("1").spawn().unwrap();
  let mut janitor = spawn_janitor(&tree, parent.id(), &workdir);
  parent.wait().unwrap();
  let status = janitor.wait().unwrap();
  assert!(status.success());
  assert!(!workdir.exists());
}

// Normal path: the launcher SIGTERMs the janitor at shutdown; the
// removal duty runs on this path too (the launcher's own attempt can
// lose the pinned-namespace race).
#[test]
fn removes_the_workdir_on_normal_shutdown() {
  let tree = Tree::new("sigterm");
  let workdir = tree.workdir();
  let mut parent = Command::new("sleep").arg("30").spawn().unwrap();
  let mut janitor = spawn_janitor(&tree, parent.id(), &workdir);
  // Give the janitor time to install its SIGTERM handler.
  std::thread::sleep(Duration::from_millis(300));
  unsafe { libc::kill(janitor.id() as i32, libc::SIGTERM) };
  let status = janitor.wait().unwrap();
  unsafe { libc::kill(parent.id() as i32, libc::SIGKILL) };
  parent.wait().unwrap();
  assert!(status.success());
  assert!(!workdir.exists());
}
