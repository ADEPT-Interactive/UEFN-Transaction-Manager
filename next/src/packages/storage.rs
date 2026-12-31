use super::*;
use std::io::{ErrorKind, Seek, SeekFrom};

pub(super) fn present(p: &Path) -> Result<bool> {
    match p.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn local(p: &Path) -> Result<PathBuf> {
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("Choose a direct package path without parent components.".into());
    }
    let absolute = std::path::absolute(p)?;
    #[cfg(windows)]
    {
        use std::path::Prefix;
        if !matches!(absolute.components().next(),Some(Component::Prefix(prefix)) if matches!(prefix.kind(),Prefix::Disk(_)|Prefix::VerbatimDisk(_)))
        {
            return Err("An update must be selected on a local drive.".into());
        }
    }
    Ok(absolute)
}
fn regular(p: &Path, directory: bool) -> Result<fs::Metadata> {
    let meta = p.symlink_metadata()?;
    if (directory && !meta.is_dir()) || (!directory && !meta.is_file()) {
        return Err("Unexpected file type or link in package path.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("Package paths cannot cross a reparse point.".into());
        }
    }
    Ok(meta)
}
pub(super) fn local_dir(p: &Path) -> Result<PathBuf> {
    let root = local(p)?;
    for segment in root.ancestors().collect::<Vec<_>>().into_iter().rev() {
        regular(segment, true)?;
    }
    Ok(root)
}
fn open(p: &Path) -> Result<File> {
    regular(p, false)?;
    let mut opts = File::options();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1).custom_flags(0x00200000); // read sharing only, open reparse point itself
    }
    let file = opts.open(p)?;
    let m = file.metadata()?;
    if !m.is_file() {
        return Err("Expected a package file.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 || m.mode() & 0o6000 != 0 {
            return Err("Links and elevated file modes are not supported.".into());
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // File owns the handle for this call. The system initializes the output on success.
        let info = unsafe {
            if GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            info.assume_init()
        };
        if info.nNumberOfLinks != 1 || info.dwFileAttributes & 0x400 != 0 {
            return Err("Linked package files are not supported.".into());
        }
    }
    Ok(file)
}
pub(super) fn read_small(p: &Path, limit: u64) -> Result<Vec<u8>> {
    let f = open(p)?;
    let mut data = Vec::new();
    f.take(limit + 1).read_to_end(&mut data)?;
    if data.is_empty() || data.len() as u64 > limit {
        return Err("Invalid package metadata size.".into());
    }
    Ok(data)
}

pub(super) fn scan(
    root: &Path,
    prefix: &str,
    files: &mut HashSet<String>,
    folders: &mut HashSet<String>,
) -> Result<()> {
    for item in fs::read_dir(root)? {
        let item = item?;
        let leaf = item
            .file_name()
            .into_string()
            .map_err(|_| "Non-text filename in package.")?;
        let name = format!("{prefix}{leaf}");
        if folders.remove(&name) {
            regular(&item.path(), true)?;
            scan(&item.path(), &format!("{name}/"), files, folders)?;
        } else if !files.remove(&name) {
            return Err("Unexpected file or directory. Use a new extraction directory.".into());
        }
    }
    Ok(())
}
fn native(file: &mut File, name: &str) -> Result<()> {
    if !matches!(name, CLI | GUI | LOADER) {
        return Ok(());
    }
    let mut b = [0u8; 64];
    file.read_exact(&mut b)?;
    if WINDOWS {
        let offset = u32::from_le_bytes([b[60], b[61], b[62], b[63]]) as u64;
        if &b[..2] != b"MZ" || !(64..=1048576).contains(&offset) {
            return Err("Invalid Windows binary header.".into());
        }
        file.seek(SeekFrom::Start(offset))?;
        let mut pe = [0u8; 26];
        file.read_exact(&mut pe)?;
        let dll = pe[23] & 0x20 != 0;
        if &pe[..6] != b"PE\0\0\x64\x86"
            || pe[22] & 2 == 0
            || dll != (name == LOADER)
            || pe[24..26] != [11, 2]
        {
            return Err("Wrong Windows machine, executable or loader type.".into());
        }
    } else {
        if &b[..7] != b"\x7fELF\x02\x01\x01"
            || !matches!(b[16], 2 | 3)
            || b[17] != 0
            || b[18..20] != [62, 0]
        {
            return Err("Expected an x86-64 Linux executable.".into());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if file.metadata()?.permissions().mode() & 0o100 == 0 {
                return Err("Extract the native Linux executables with their execute bit.".into());
            }
        }
    }
    file.rewind()?;
    Ok(())
}
fn new_file(path: &Path, executable: bool) -> Result<File> {
    let mut o = File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(if executable { 0o700 } else { 0o600 });
    }
    #[cfg(windows)]
    let _ = executable;
    Ok(o.open(path)?)
}
pub(super) fn private_dir(p: &Path) -> Result<()> {
    let options = &mut fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        options.mode(0o700);
    }
    options.create(p)?;
    Ok(())
}
pub(super) fn flush_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    #[cfg(windows)]
    let _ = dir;
    Ok(())
}

pub(super) fn verify_file(
    source: &Path,
    name: &str,
    info: &Entry,
    output: Option<&Path>,
) -> Result<()> {
    let mut input = open(source)?;
    if input.metadata()?.len() != info.size {
        return Err(format!("Wrong file length for {name}.").into());
    }
    native(&mut input, name)?;
    let mut target = if let Some(p) = output {
        ensure_dirs(p.parent().ok_or("Missing destination.")?)?;
        Some(new_file(p, matches!(name, GUI | CLI))?)
    } else {
        None
    };
    let mut buf = [0; 64 * 1024];
    let mut hasher = Sha256::new();
    let mut size = 0;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > info.size {
            return Err(format!("{name} changed during verification.").into());
        }
        hasher.update(&buf[..n]);
        if let Some(out) = target.as_mut() {
            out.write_all(&buf[..n])?;
        }
    }
    if size != info.size || format!("{:x}", hasher.finalize()) != info.sha {
        return Err(format!("{name} failed SHA-256 verification.").into());
    }
    if let Some(f) = target {
        f.sync_all()?;
    }
    Ok(())
}
pub(super) fn ensure_dirs(dir: &Path) -> Result<()> {
    let mut create = vec![];
    for item in dir.ancestors() {
        if present(item)? {
            local_dir(item)?;
            break;
        }
        create.push(item);
    }
    for path in create.into_iter().rev() {
        private_dir(path)?;
        if let Some(parent) = path.parent() {
            flush_dir(parent)?;
        }
    }
    Ok(())
}
pub(super) fn write_new(p: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = new_file(p, false)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}
pub(super) fn new_pending(dir: &Path, label: &str) -> Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let candidate = dir.join(format!(".{label}-{}-{stamp}", std::process::id()));
    private_dir(&candidate)?;
    Ok(candidate)
}
pub(super) fn open_store(p: &Path, allow_create: bool) -> Result<(PathBuf, File)> {
    let dir = local(p)?;
    let marker = dir.join("UTM-UPDATE-STORE");
    if !present(&dir)? && allow_create {
        ensure_dirs(dir.parent().ok_or("Missing application directory.")?)?;
        private_dir(&dir)?;
        write_new(&marker, b"utm.update-store.1\n")?;
        write_new(&dir.join("writer.lock"), b"utm\n")?;
        flush_dir(&dir)?;
    }
    local_dir(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = fs::metadata(&dir)?;
        if m.mode() & 0o077 != 0 || m.uid() != fs::metadata("/proc/self")?.uid() {
            return Err("The native update store must be private to the current user.".into());
        }
    }
    if read_small(&marker, 64)? != b"utm.update-store.1\n" {
        return Err("Choose a dedicated UTM update store.".into());
    }
    let lock = dir.join("writer.lock");
    if read_small(&lock, 64)? != b"utm\n" {
        return Err("Invalid update store lock.".into());
    }
    let f = File::options().read(true).write(true).open(lock)?;
    f.try_lock()
        .map_err(|_| "Update store busy. Retry after the current review.")?;
    Ok((dir, f))
}
