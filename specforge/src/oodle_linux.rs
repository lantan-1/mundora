//! Linux x86-64 editor-only importer. The player never links or loads this library.
//! Only verified bytes from the explicit UE root may be mapped as executable code.
use super::R;
use std::{
    cell::OnceCell,
    ffi::{c_char, c_int, c_void, CStr, CString},
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::{fd::{AsRawFd, FromRawFd}, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::null_mut,
};

const FILE: &str = "Engine/Source/Programs/Shared/EpicGames.Oodle/2.9.10/runtimes/linux-x64/native/liboo2core.so";
const LENGTH: usize = 685360;
const SHA256: &[u8] = b"ed7e98f70be1254a80644efd3ae442ff61f854a2fe9debb0b978b95289884e9c";
const G_CHECKSUM_SHA256: c_int = 2;
const O_NOFOLLOW: c_int = 0x20000;
const O_NONBLOCK: c_int = 0x800;
const MFD_CLOEXEC: u32 = 1;
const MFD_ALLOW_SEALING: u32 = 2;
const F_ADD_SEALS: c_int = 1033;
const SEAL_ALL: c_int = 1 | 2 | 4 | 8; // SEAL, SHRINK, GROW, WRITE
const RTLD_NOW: c_int = 2;

type Handle = *mut c_void;
type Decompress = unsafe extern "C" fn(
    *const u8, isize, *mut u8, isize, c_int, c_int, c_int,
    Handle, isize, Handle, Handle, Handle, isize, c_int,
) -> isize;

// GLib is already used by the Linux image loader.
#[link(name="libglib-2.0.so.0",kind="dylib",modifiers="+verbatim")]
extern "C" {
    fn g_compute_checksum_for_data(kind: c_int, data: *const u8, n: usize) -> *mut c_char;
    fn g_free(p: Handle);
}
#[link(name="dl")]
extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> Handle;
    fn dlsym(handle: Handle, name: *const c_char) -> Handle;
    fn dlclose(handle: Handle) -> c_int;
}
extern "C" {
    fn memfd_create(name: *const c_char, flags: u32) -> c_int;
    fn fcntl(fd: c_int, op: c_int, ...) -> c_int;
}

fn verified(bytes: &[u8]) -> bool {
    if bytes.len() != LENGTH { return false; }
    // SAFETY: valid slice; GLib returns an owned NUL-terminated string or null.
    unsafe {
        let hash = g_compute_checksum_for_data(G_CHECKSUM_SHA256, bytes.as_ptr(), bytes.len());
        if hash.is_null() { return false; }
        let ok = CStr::from_ptr(hash).to_bytes() == SHA256;
        g_free(hash.cast());
        ok
    }
}

struct Library {
    handle: Handle,
    decode: Decompress,
    // Keep the fd number stable until dlclose, including for concurrent codecs.
    _sealed: File,
}
impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: this object owns exactly one successful dlopen reference.
        unsafe { dlclose(self.handle); }
    }
}

impl Library {
    fn load(path: &Path) -> R<Self> {
        let mut file = OpenOptions::new().read(true).custom_flags(O_NOFOLLOW | O_NONBLOCK)
            .open(path).map_err(|_|"需要 UE 5.9 Linux x64 官方 Oodle 2.9.10 开发组件，请检查 UE 根目录")?;
        let stat = file.metadata().map_err(|_|"无法读取 Oodle 开发组件信息")?;
        if !stat.is_file() || stat.len() != LENGTH as u64 { return Err("Oodle 开发组件类型或大小不匹配"); }
        let mut bytes = vec![0; LENGTH];
        file.read_exact(&mut bytes).map_err(|_|"Oodle 开发组件文件不完整")?;
        if !verified(&bytes) { return Err("Oodle 开发组件与已验证的 SHA-256 不符"); }

        // Load the checked bytes, not a second lookup of a mutable pathname.
        // SAFETY: constant C string, Linux x86-64 flags. Take ownership only on success.
        let fd = unsafe { memfd_create(c"specforge-editor-codec".as_ptr(), MFD_CLOEXEC | MFD_ALLOW_SEALING) };
        if fd < 0 { return Err("无法为 Oodle 创建内存文件"); }
        let mut sealed = unsafe { File::from_raw_fd(fd) };
        sealed.write_all(&bytes).map_err(|_|"写入 Oodle 内存副本失败")?;
        // SAFETY: the live fd belongs to sealed. F_ADD_SEALS expects one int.
        if unsafe { fcntl(sealed.as_raw_fd(), F_ADD_SEALS, SEAL_ALL) } != 0 {
            return Err("无法锁定 Oodle 的已校验内存副本");
        }
        let name = CString::new(format!("/proc/self/fd/{fd}")).unwrap();
        // SAFETY: the fd contains the pinned unmodifiable ELF. Its function ABI
        // matches the 2.9.10 Linux x64 SDK and the handle outlives the pointer.
        unsafe {
            let handle = dlopen(name.as_ptr(), RTLD_NOW);
            if handle.is_null() { return Err("加载已验证的 Linux Oodle 失败，请检查系统动态库及内存文件支持"); }
            let addr = dlsym(handle, c"OodleLZ_Decompress".as_ptr());
            if addr.is_null() {
                dlclose(handle);
                return Err("缺少 Oodle 解压接口");
            }
            Ok(Self { handle, decode: std::mem::transmute::<Handle,Decompress>(addr), _sealed: sealed })
        }
    }
}

pub struct Codec {
    path: PathBuf,
    library: OnceCell<R<Library>>,
}
impl Codec {
    pub fn open(root: &Path) -> R<Self> {
        // Uncompressed UE assets and skeletal editor streams remain usable on
        // machines with no Oodle installation.
        Ok(Self { path: root.join(FILE), library: OnceCell::new() })
    }
    fn library(&self) -> R<&Library> {
        self.library.get_or_init(|| Library::load(&self.path)).as_ref().map_err(|&m|m)
    }
    pub fn verify(&self) -> R<()> { self.library().map(|_|()) }
    pub fn decode(&self, input: &[u8], out: &mut [u8]) -> R<()> {
        if input.is_empty() || input.len() >= out.len() || out.len() > (1 << 24) {
            return Err("Oodle 压缩块尺寸超出范围");
        }
        let library = self.library()?;
        // SAFETY: non-overlapping live slices, bounded lengths, no callbacks or
        // user scratch memory. FuzzSafe=Yes, unthreaded, require exact output.
        let got = unsafe {
            (library.decode)(input.as_ptr(), input.len() as isize, out.as_mut_ptr(), out.len() as isize,
                1, 0, 0, null_mut(), 0, null_mut(), null_mut(), null_mut(), 0, 3)
        };
        if got != out.len() as isize { return Err("Oodle 网格块解压长度不匹配"); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_dependency_is_lazy_and_bad_inputs_do_not_load_code() {
        let c = Codec::open(Path::new("unused-no-ue-root")).unwrap();
        assert!(c.library.get().is_none());
        for bad in [&[][..], &[1;4][..], &[0;5][..]] {
            assert!(c.decode(bad,&mut [0;4]).is_err());
        }
        assert!(c.library.get().is_none());
        assert!(c.verify().is_err());
        assert!(c.library.get().is_some());
    }
    #[test]
    fn matching_size_alone_cannot_authorize_a_library() {
        assert!(!verified(&[]));
        assert!(!verified(&vec![0; LENGTH]));
    }
}
