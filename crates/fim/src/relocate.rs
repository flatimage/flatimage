//! First-run relocation: moves execution off the on-disk image (detected by
//! file size > ELF size) onto an extracted copy, freeing the original file
//! so its appended filesystems can be mounted.

use crate::config::Dir;
use crate::internal::elf::Elf;
use crate::internal::ffi::Cstr;
use crate::internal::fs::Fs;
use crate::layer::frames::Frames;
use crate::reserved::Store;
use anyhow::{ensure, Context, Result};
use std::ffi::{CString, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The ordered embedded-tool list (the deploy pipeline's TOOLS order),
/// embedded at build time.
const TOOLS_JSON: &str = include_str!(env!("FIM_FILE_TOOLS"));

const TOOL_MODE: u32 = 0o775;

/// The busybox applets linked under `app/sbin/` — a fixed build-time list,
/// so the materialized sbin set is deterministic and relocation spawns no
/// processes.
#[rustfmt::skip]
const BUSYBOX_APPLETS: [&str; 403] = [
    "[","[[","acpid","add-shell","addgroup","adduser","adjtimex","arch","arp","arping","ascii","ash","awk","base32","base64",
    "basename","bc","beep","blkdiscard","blkid","blockdev","bootchartd","brctl","bunzip2","bzcat","bzip2","cal","cat","chat",
    "chattr","chgrp","chmod","chown","chpasswd","chpst","chroot","chrt","chvt","cksum","clear","cmp","comm","conspy","cp","cpio",
    "crc32","crond","crontab","cryptpw","cttyhack","cut","date","dc","dd","deallocvt","delgroup","deluser","depmod","devmem",
    "df","dhcprelay","diff","dirname","dmesg","dnsd","dnsdomainname","dos2unix","dpkg","dpkg-deb","du","dumpkmap",
    "dumpleases","echo","ed","egrep","eject","env","envdir","envuidgid","ether-wake","expand","expr","factor","fakeidentd",
    "fallocate","false","fatattr","fbset","fbsplash","fdflush","fdformat","fdisk","fgconsole","fgrep","find","findfs",
    "flock","fold","free","freeramdisk","fsck","fsck.minix","fsfreeze","fstrim","fsync","ftpd","ftpget","ftpput","fuser",
    "getfattr","getopt","getty","grep","groups","gunzip","gzip","halt","hd","hdparm","head","hexdump","hexedit","hostid",
    "hostname","httpd","hush","hwclock","i2cdetect","i2cdump","i2cget","i2cset","i2ctransfer","id","ifconfig","ifdown",
    "ifenslave","ifplugd","ifup","inetd","init","insmod","install","ionice","iostat","ip","ipaddr","ipcalc","ipcrm","ipcs",
    "iplink","ipneigh","iproute","iprule","iptunnel","kbd_mode","kill","killall","killall5","klogd","last","less","link",
    "linux32","linux64","linuxrc","ln","loadfont","loadkmap","logger","login","logname","logread","losetup","lpd","lpq",
    "lpr","ls","lsattr","lsmod","lsof","lspci","lsscsi","lsusb","lzcat","lzma","lzop","makedevs","makemime","man","md5sum",
    "mdev","mesg","microcom","mim","mkdir","mkdosfs","mke2fs","mkfifo","mkfs.ext2","mkfs.minix","mkfs.vfat","mknod",
    "mkpasswd","mkswap","mktemp","modinfo","modprobe","more","mount","mountpoint","mpstat","mt","mv","nameif","nanddump",
    "nandwrite","nbd-client","nc","netstat","nice","nl","nmeter","nohup","nologin","nproc","nsenter","nslookup","ntpd","od",
    "openvt","partprobe","passwd","paste","patch","pgrep","pidof","ping","ping6","pipe_progress","pivot_root","pkill",
    "pmap","popmaildir","poweroff","powertop","printenv","printf","ps","pscan","pstree","pwd","pwdx","raidautorun","rdate",
    "rdev","readahead","readlink","readprofile","realpath","reboot","reformime","remove-shell","renice","reset",
    "resize","resume","rev","rm","rmdir","rmmod","route","rpm","rpm2cpio","rtcwake","run-init","run-parts","runlevel",
    "runsv","runsvdir","rx","script","scriptreplay","sed","seedrng","sendmail","seq","setarch","setconsole","setfattr",
    "setfont","setkeycodes","setlogcons","setpriv","setserial","setsid","setuidgid","sh","sha1sum","sha256sum",
    "sha3sum","sha512sum","showkey","shred","shuf","slattach","sleep","smemcap","softlimit","sort","split","ssl_client",
    "start-stop-daemon","stat","strings","stty","su","sulogin","sum","sv","svc","svlogd","svok","swapoff","swapon",
    "switch_root","sync","sysctl","syslogd","tac","tail","tar","taskset","tc","tcpsvd","tee","telnet","telnetd","test","tftp",
    "tftpd","time","timeout","top","touch","tr","traceroute","traceroute6","tree","true","truncate","ts","tsort","tty",
    "ttysize","tunctl","ubiattach","ubidetach","ubimkvol","ubirename","ubirmvol","ubirsvol","ubiupdatevol","udhcpc",
    "udhcpc6","udhcpd","udpsvd","uevent","umount","uname","unexpand","uniq","unix2dos","unlink","unlzma","unshare","unxz",
    "unzip","uptime","users","usleep","uudecode","uuencode","vconfig","vi","vlock","volname","w","wall","watch","watchdog",
    "wc","wget","which","who","whoami","whois","xargs","xxd","xz","xzcat","yes","zcat","zcip",
];

/// One first-run relocation of the on-disk image into the runtime tree.
pub struct Relocation {
  path_self: PathBuf,
  dir: Dir,
}

impl Relocation {
  /// Relocate if appended data is still present; otherwise a no-op that
  /// derives `FIM_BIN_SELF` from argv[0]. Never returns after a real
  /// relocation — it re-executes the extracted boot binary.
  pub fn run(argv: &[OsString]) -> Result<()> {
    let path_self = std::fs::read_link("/proc/self/exe").context("read /proc/self/exe")?;
    let elf_size = Elf::payload_offset(&path_self, 0)?;
    if std::fs::metadata(&path_self)?.len() == elf_size {
      let image = argv.first().context("empty argv on a relocated boot")?;
      std::env::set_var("FIM_BIN_SELF", std::fs::canonicalize(image).context("canonicalize argv[0]")?);
      return Ok(());
    }
    // Save the original path before relocation. Setting FIM_BIN_SELF first
    // lets the boot phase build the same Dir topology the runtime builds —
    // the tree is defined once, in config.
    std::env::set_var("FIM_BIN_SELF", &path_self);
    let dir = Dir::new()?;
    dir.materialize()?;
    let relocation = Relocation { path_self, dir };

    // fim_boot is the leading ELF.
    let fim_boot = relocation.dir.path_bin("fim_boot");
    if !fim_boot.exists() {
      Fs::copy_range(&relocation.path_self, &fim_boot, (0, elf_size))?;
    }
    chmod(&fim_boot, TOOL_MODE);

    let start = std::time::Instant::now();
    let offset = relocation.extract_tools(elf_size)?;
    relocation.install_dwarfs_symlinks()?;
    let elapsed = start.elapsed();
    relocation.install_busybox_symlinks();

    std::env::set_var("FIM_OFFSET", offset.to_string());
    ensure!(offset == Store::offset(), "Broken image actual offset({offset}) != offset({})", Store::offset());
    log::debug!("FIM_OFFSET: {offset}");

    // Print the layer offset and exit, for mounting the appended
    // filesystems manually.
    if std::env::var("FIM_MAIN_OFFSET").is_ok() {
      println!("{offset}");
      std::process::exit(0);
    }

    log::debug!("Copy binaries finished in '{}' ms", elapsed.as_millis());

    relocation.reexec(argv, &fim_boot)
  }

  /// Extract each appended tool frame in TOOLS order (tools already present
  /// are skipped), returning the offset just past the last tool — where the
  /// reserved region begins.
  fn extract_tools(&self, offset_tools: u64) -> Result<u64> {
    let tools: Vec<String> = serde_json::from_str(TOOLS_JSON).context("parse tools list")?;
    let mut offset_end = offset_tools;
    // The tool list drives the zip so the frame walk never reads past the
    // last tool into the reserved region.
    for (tool, frame) in tools.iter().zip(Frames::iter(&self.path_self, offset_tools)) {
      let dst = self.dir.path_bin(tool);
      log::debug!("Writting binary file '{}'", dst.display());
      if !dst.exists() {
        Fs::copy_range(&self.path_self, &dst, (frame.offset, frame.end()))?;
        chmod(&dst, TOOL_MODE);
      }
      offset_end = frame.end();
    }
    Ok(offset_end)
  }

  /// dwarfs multi-call symlinks.
  fn install_dwarfs_symlinks(&self) -> Result<()> {
    let dwarfs_aio = self.dir.path_bin("dwarfs_aio");
    for name in ["dwarfs", "mkdwarfs", "dwarfsck", "dwarfsextract"] {
      symlink_atomic(&dwarfs_aio, &self.dir.path_bin(name))?;
    }
    Ok(())
  }

  /// busybox applet symlinks (fixed list — see BUSYBOX_APPLETS).
  fn install_busybox_symlinks(&self) {
    let busybox = self.dir.path_bin("busybox");
    for applet in BUSYBOX_APPLETS {
      let _ = symlink_atomic(&busybox, &self.dir.path_sbin(applet));
    }
  }

  /// Re-exec the extracted boot binary. argv[0] carries the reliable image
  /// path (/proc/self/exe) so fim_boot's early-return derives FIM_BIN_SELF
  /// from it.
  fn reexec(&self, argv: &[OsString], fim_boot: &Path) -> Result<()> {
    let prog = CString::new(fim_boot.as_os_str().as_bytes())?;
    let mut cargv: Vec<CString> = argv
      .iter()
      .filter_map(|a| Cstr::bytes(a.as_bytes().to_vec()).ok())
      .collect();
    if let Some(first) = cargv.first_mut() {
      *first = CString::new(self.path_self.as_os_str().as_bytes())?;
    }
    nix::unistd::execv(&prog, &cargv).context("execve fim_boot")?;
    unreachable!("execv returns only on error")
  }
}

fn chmod(path: &Path, mode: u32) {
  let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

/// Atomically install a symlink `link -> target`: create it under a unique
/// per-process name, then rename into place. The rename replaces whatever is
/// there in one step, so concurrent launches cannot collide on "File exists"
/// and a stale/wrong link gets overwritten.
fn symlink_atomic(target: &Path, link: &Path) -> Result<()> {
  // Already the intended link — leave it in place.
  if link.is_symlink() && std::fs::read_link(link).ok().as_deref() == Some(target) {
    return Ok(());
  }
  let tmp = link.with_extension(format!("{}", std::process::id()));
  let _ = std::fs::remove_file(&tmp);
  std::os::unix::fs::symlink(target, &tmp).with_context(|| format!("symlink '{}'", link.display()))?;
  std::fs::rename(&tmp, link).with_context(|| format!("rename symlink into '{}'", link.display()))?;
  Ok(())
}
