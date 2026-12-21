//! Offline importer only. Resolve only Epic's pinned development libraries.
//! Never search the game's working directory or load a path supplied by a level.
#[cfg(not(all(target_os="linux",target_arch="x86_64",target_env="gnu")))]
use std::path::Path;
type R<T> = std::result::Result<T, &'static str>;
#[cfg(windows)]
mod native {
	use super::*;
	use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr::null_mut};
	type P = *mut c_void;
	#[link(name = "kernel32")]
	extern "system" {
		fn LoadLibraryExW(p: *const u16, reserved: P, flags: u32) -> P;
		fn GetProcAddress(module: P, name: *const u8) -> P;
		fn FreeLibrary(module: P) -> i32;
	}
	#[link(name = "bcrypt")]
	extern "system" {
		fn BCryptOpenAlgorithmProvider(out: *mut P, alg: *const u16, provider: *const u16, flags: u32) -> i32;
		fn BCryptHash(alg: P, key: P, keysize: u32, input: *const u8, len: u32, result: *mut u8, n: u32) -> i32;
		fn BCryptCloseAlgorithmProvider(alg: P, flags: u32) -> i32;
	}
	fn verified(data: &[u8]) -> bool {
		let mut hash = [0u8; 32];
		let mut provider = null_mut();
		let name: Vec<u16> = "SHA256\0".encode_utf16().collect();
		// SAFETY: the algorithm provider has one owner and the hash output has exactly 32 bytes.
		unsafe {
			if BCryptOpenAlgorithmProvider(&mut provider, name.as_ptr(), std::ptr::null(), 0) != 0 {
				return false;
			}
			let ok = BCryptHash(
				provider,
				null_mut(),
				0,
				data.as_ptr(),
				data.len() as u32,
				hash.as_mut_ptr(),
				32,
			) == 0;
			BCryptCloseAlgorithmProvider(provider, 0);
			ok && hash.iter().map(|n| format!("{n:02x}")).collect::<String>()
				== "6f5d41a7892ea6b2db420f2458dad2f84a63901c9a93ce9497337b16c195f457"
		}
	}
	type Decompress = unsafe extern "system" fn(
		*const u8,
		isize,
		*mut u8,
		isize,
		i32,
		i32,
		i32,
		P,
		isize,
		P,
		P,
		P,
		isize,
		i32,
	) -> isize;
	pub struct Codec {
		handle: P,
		call: Decompress,
	}
	impl Drop for Codec {
		fn drop(&mut self) {
			unsafe {
				FreeLibrary(self.handle);
			}
		}
	}
	impl Codec {
		pub fn open(root: &Path) -> R<Self> {
			use std::os::windows::fs::OpenOptionsExt;
			let file = root
				.join("Engine/Source/Programs/Shared/EpicGames.Oodle/2.9.10/runtimes/win-x64/native/oo2core.dll")
				.canonicalize()
				.map_err(|_| "缺少 UE 5.9 官方 Win64 Oodle 离线工具")?;
			let mut f = std::fs::OpenOptions::new()
				.read(true)
				.share_mode(1)
				.open(&file)
				.map_err(|_| "不能打开 UE 工具")?;
			let mut buf = vec![0u8; 637952];
			if f.metadata().map_err(|_| "无法查询 UE 工具")?.len() != buf.len() as u64 {
				return Err("UE 开发组件大小不匹配");
			}
			std::io::Read::read_exact(&mut f, &mut buf).map_err(|_| "UE 工具文件不完整")?;
			if !verified(&buf) {
				return Err("UE 开发组件与已校验的 5.9.0 版本不一致");
			}
			let wide: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
			// SAFETY: absolute, verified DLL kept read-locked until loaded, system-only dependency search.
			unsafe {
				let handle = LoadLibraryExW(wide.as_ptr(), null_mut(), 0x800);
				if handle.is_null() {
					return Err("UE 解压组件加载失败");
				}
				let addr = GetProcAddress(handle, b"OodleLZ_Decompress\0".as_ptr());
				if addr.is_null() {
					FreeLibrary(handle);
					return Err("缺少 Oodle 解压接口");
				}
				Ok(Self {
					handle,
					call: std::mem::transmute::<P, Decompress>(addr),
				})
			}
		}
		pub fn verify(&self) -> R<()> { Ok(()) }
		pub fn decode(&self, input: &[u8], out: &mut [u8]) -> R<()> {
			// FuzzSafe=Yes, unthreaded. Both buffer lengths are checked before calling.
			let got = unsafe {
				(self.call)(
					input.as_ptr(),
					input.len() as isize,
					out.as_mut_ptr(),
					out.len() as isize,
					1,
					0,
					0,
					null_mut(),
					0,
					null_mut(),
					null_mut(),
					null_mut(),
					0,
					3,
				)
			};
			if got != out.len() as isize {
				return Err("Oodle 网格块解压长度不匹配");
			}
			Ok(())
		}
	}
}
#[cfg(windows)]
pub use native::Codec;
#[cfg(all(target_os="linux",target_arch="x86_64",target_env="gnu"))]
#[path="oodle_linux.rs"]
mod linux;
#[cfg(all(target_os="linux",target_arch="x86_64",target_env="gnu"))]
pub use linux::Codec;
#[cfg(not(any(windows,all(target_os="linux",target_arch="x86_64",target_env="gnu"))))]
pub struct Codec;
#[cfg(not(any(windows,all(target_os="linux",target_arch="x86_64",target_env="gnu"))))]
impl Codec {
	pub fn open(_: &Path) -> R<Self> {
		// Uncompressed payloads can be read without a proprietary codec.
		Ok(Self)
	}
	pub fn verify(&self) -> R<()> { Err("此平台暂不支持 Oodle 开发组件") }
	pub fn decode(&self, _: &[u8], _: &mut [u8]) -> R<()> {
		Err("此块需要 Oodle 解压，请在配有 UE 5.9 官方开发组件的 Win64 或 Linux x64 上导入")
	}
}
