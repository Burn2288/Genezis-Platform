//! Infrastructure characterization only. No product test, delay or retry.
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("This preflight requires Linux x86_64");
use std::{
    env, fs,
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::PathBuf,
};
#[repr(C)]
#[derive(Default)]
struct StatFs {
    kind: i64,
    block_size: i64,
    blocks: u64,
    free: u64,
    available: u64,
    files: u64,
    free_files: u64,
    fsid: [i32; 2],
    name_length: i64,
    fragment_size: i64,
    flags: i64,
    spare: [i64; 4],
}
unsafe extern "C" {
    fn fstatfs(fd: i32, stat: *mut StatFs) -> i32;
}
fn fields(m: &fs::Metadata) -> [i128; 10] {
    [
        m.dev() as i128,
        m.ino() as i128,
        m.mode() as i128,
        m.uid() as i128,
        m.gid() as i128,
        m.nlink() as i128,
        m.rdev() as i128,
        m.size() as i128,
        m.mtime() as i128 * 1_000_000_000 + m.mtime_nsec() as i128,
        m.ctime() as i128 * 1_000_000_000 + m.ctime_nsec() as i128,
    ]
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let observe = args == ["--observe"];
    assert!(
        observe || args == ["--require-tmpfs"],
        "explicit preflight mode required"
    );
    let tmpdir_was_set = env::var_os("TMPDIR").is_some();
    assert!(
        observe || tmpdir_was_set,
        "explicit TMPDIR required for admission"
    );
    let selected = env::temp_dir()
        .to_str()
        .expect("UTF8 temporary path")
        .to_owned();
    assert!(
        selected
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b)),
        "ASCII temporary path required"
    );
    let base = PathBuf::from(&selected);
    assert!(base.is_absolute() && fs::symlink_metadata(&base).unwrap().is_dir());
    assert_eq!(
        env::temp_dir(),
        base,
        "Rust temp directory observation changed"
    );
    if let Some(requested) = env::var_os("TMPDIR") {
        assert_eq!(
            PathBuf::from(requested),
            base,
            "Rust TMPDIR resolution mismatch"
        );
    }
    let root = base.join(format!("genezis-fs-preflight-{}", std::process::id()));
    fs::create_dir(&root).expect("fresh owned probe directory required");
    let result = (|| -> std::io::Result<(Vec<i128>, Vec<i128>, i64, u64)> {
        let pinned = fs::File::open(&root)?;
        let mut filesystem = StatFs::default();
        // Linux x86_64 statfs ABI. Reads metadata only from our pinned temp FD.
        if unsafe { fstatfs(pinned.as_raw_fd(), &mut filesystem) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let before = fields(&pinned.metadata()?);
        fs::write(root.join("new"), b"x")?;
        let after = fields(&pinned.metadata()?);
        Ok((
            before.to_vec(),
            after.to_vec(),
            filesystem.kind,
            filesystem
                .available
                .saturating_mul(filesystem.block_size as u64),
        ))
    })();
    fs::remove_dir_all(&root).expect("remove only our own probe directory");
    let (before, after, magic, free_bytes) = result.expect("filesystem observation failed");
    let size_changed = before[7] != after[7];
    let timestamp_changed = before[8] != after[8] || before[9] != after[9];
    let tmpfs = magic == 0x01021994;
    let enough_space = free_bytes >= 512 * 1024 * 1024;
    let admitted = tmpfs && size_changed && enough_space;
    let status = if observe {
        "OBSERVATION_ONLY_NOT_QUALIFICATION"
    } else if admitted {
        "TMPFS_CAPABILITY_PREFLIGHT_PASSED_NOT_QUALIFICATION"
    } else {
        "INFRASTRUCTURE_UNAVAILABLE_NO_PRODUCT_RUN"
    };
    println!(
        "{{\"status\":\"{status}\",\"selected_TMPDIR\":\"{selected}\",\"rust_temp_dir_matches\":true,\"TMPDIR_was_set\":{tmpdir_was_set},\"filesystem_magic\":{magic},\"tmpfs\":{tmpfs},\"available_bytes_before_probe\":{free_bytes},\"required_available_bytes\":536870912,\"before\":{before:?},\"after\":{after:?},\"field_order\":[\"dev\",\"ino\",\"mode\",\"uid\",\"gid\",\"nlink\",\"rdev\",\"size\",\"mtime_ns\",\"ctime_ns\"],\"directory_size_changed\":{size_changed},\"timestamps_changed\":{timestamp_changed},\"same_comparison_fields\":{},\"observations\":1,\"sleep_or_retry\":false,\"product_test_run\":false}}",
        before == after
    );
    if !observe && !admitted {
        std::process::exit(2)
    }
}
