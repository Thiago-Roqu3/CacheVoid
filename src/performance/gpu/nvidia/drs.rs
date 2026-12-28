//! Public NVAPI DRS v1 ABI from NVIDIA/nvapi (nvapi.h and nvapi_interface.h).
//! All handles live within one session on the calling thread. Only save()
//! persists a staged edit. There are no clock or voltage functions here.
use super::{Driver, State, profile};
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use std::{
    ffi::c_void,
    io::{Error, ErrorKind, Result},
    ptr::null_mut,
};

type H = *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type SessionFn = unsafe extern "C" fn(H) -> i32;
type SettingFn = unsafe extern "C" fn(H, H, u32) -> i32;
type Query = unsafe extern "C" fn(u32) -> H;
type WordBlock = [u32; 1025]; // 4096 bytes plus the binary length, pack(4)
#[repr(C)]
struct Setting {
    version: u32,
    name: [u16; 2048],
    id: u32,
    kind: u32,
    location: u32,
    predefined: u32,
    valid: u32,
    factory: WordBlock,
    current: WordBlock,
}
const _: () = assert!(size_of::<Setting>() == 12320);
impl Setting {
    fn new(id: u32) -> Self {
        // All fields are integer arrays.
        let mut v: Self = unsafe { std::mem::zeroed() };
        v.version = 0x10000 | size_of::<Self>() as u32;
        v.id = id;
        v
    }
}
fn check(code: i32) -> Result<()> {
    match code {
        0 => Ok(()),
        -163 => Err(Error::other("NVAPI • perfil ausente no driver NVIDIA.")),
        _ => Err(Error::other(format!("NVAPI DRS • {code}"))),
    }
}
pub(super) struct Session {
    _dll: Library,
    unload: Init,
    destroy: SessionFn,
    load: SessionFn,
    save: SessionFn,
    get: unsafe extern "C" fn(H, H, u32, *mut Setting) -> i32,
    set: unsafe extern "C" fn(H, H, *mut Setting) -> i32,
    remove: SettingFn,
    reset: SettingFn,
    values: unsafe extern "C" fn(u32, *mut u32, *mut u32) -> i32,
    session: H,
    profile: H,
    pub version: u32,
    pub gpu: String,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                (self.destroy)(self.session);
            }
            (self.unload)();
        }
    }
}
impl Session {
    pub fn open(index: u8) -> Result<Self> {
        let name = profile(index)?;
        let path = crate::performance::system_file("nvapi64.dll").ok_or(ErrorKind::NotFound)?;
        // Load the system DLL exclusively. Resolve every required function
        // before initializing, so missing APIs cannot leak a session.
        unsafe {
            let dll = Library::load_with_flags(path, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .map_err(|_| Error::other("NVAPI • driver NVIDIA indisponível."))?;
            let query = *dll
                .get::<Query>(b"nvapi_QueryInterface\0")
                .map_err(Error::other)?;
            macro_rules! api {
                ($id:expr,$ty:ty) => {{
                    let p = query($id);
                    if p.is_null() {
                        return Err(Error::other("NVAPI • função indisponível."));
                    }
                    std::mem::transmute::<H, $ty>(p)
                }};
            }
            let init = api!(0x0150e828, Init);
            let unload = api!(0xd22bdd7e, Init);
            let create = api!(0x0694d52e, unsafe extern "C" fn(*mut H) -> i32);
            let destroy = api!(0xdad9cff8, SessionFn);
            let load = api!(0x375dbd6b, SessionFn);
            let save = api!(0xfcbc7e14, SessionFn);
            let base = api!(0xda8466a0, unsafe extern "C" fn(H, *mut H) -> i32);
            let find = api!(
                0x7e4a9a0b,
                unsafe extern "C" fn(H, *const u16, *mut H) -> i32
            );
            let get = api!(
                0x73bf8338,
                unsafe extern "C" fn(H, H, u32, *mut Setting) -> i32
            );
            let set = api!(0x577dd202, unsafe extern "C" fn(H, H, *mut Setting) -> i32);
            let remove = api!(0xe4a26362, SettingFn);
            let reset = api!(0x53f0381e, SettingFn);
            let values = api!(
                0x2ec39f90,
                unsafe extern "C" fn(u32, *mut u32, *mut u32) -> i32
            );
            let version = api!(0x2926aaad, unsafe extern "C" fn(*mut u32, *mut u8) -> i32);
            let list = api!(0xe5ac921f, unsafe extern "C" fn(*mut H, *mut u32) -> i32);
            let title = api!(0xceee8e9f, unsafe extern "C" fn(H, *mut u8) -> i32);
            check(init())?;
            let mut d = Self {
                _dll: dll,
                unload,
                destroy,
                load,
                save,
                get,
                set,
                remove,
                reset,
                values,
                session: null_mut(),
                profile: null_mut(),
                version: 0,
                gpu: String::new(),
            };
            let mut branch = [0u8; 64];
            check(version(&mut d.version, branch.as_mut_ptr()))?;
            let mut devices = [null_mut(); 64];
            let mut n = 0;
            check(list(devices.as_mut_ptr(), &mut n))?;
            if d.version == 0 || !(1..=64).contains(&n) {
                return Err(ErrorKind::NotFound.into());
            }
            for &gpu in &devices[..n as usize] {
                let mut buf = [0u8; 64];
                check(title(gpu, buf.as_mut_ptr()))?;
                if !d.gpu.is_empty() {
                    d.gpu.push_str(", ");
                }
                d.gpu.push_str(&String::from_utf8_lossy(
                    buf.split(|b| *b == 0).next().unwrap_or_default(),
                ));
            }
            check(create(&mut d.session))?;
            check((d.load)(d.session))?;
            if index == 0 {
                check(base(d.session, &mut d.profile))?;
            } else {
                let mut wide = [0u16; 2048];
                for (out, c) in wide.iter_mut().zip(name.encode_utf16()) {
                    *out = c;
                }
                check(find(d.session, wide.as_ptr(), &mut d.profile))?;
            }
            if d.profile.is_null() {
                return Err(ErrorKind::NotFound.into());
            }
            Ok(d)
        }
    }
    pub fn available(&self, id: u32) -> Result<Vec<u32>> {
        // NVDRS_SETTING_VALUES: three header words, default and 100 unions.
        let mut data = vec![0u32; 3 + 101 * 1025];
        data[0] = (data.len() as u32 * 4) | 0x10000;
        let mut n = 100;
        check(unsafe { (self.values)(id, &mut n, data.as_mut_ptr()) })?;
        if data[2] != 0 || n > 100 || data[1] != n || n == 0 {
            return Err(ErrorKind::Unsupported.into());
        }
        Ok((0..n as usize).map(|i| data[3 + (i + 1) * 1025]).collect())
    }
}
impl Driver for Session {
    fn read(&self, id: u32) -> Result<State> {
        let mut v = Setting::new(id);
        let status = unsafe { (self.get)(self.session, self.profile, id, &mut v) };
        if status == -160 {
            return Ok(State::Inherited(None));
        }
        check(status)?;
        if v.id != id || v.kind != 0 || v.location > 3 {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(if v.location != 0 {
            State::Inherited(Some(v.current[0]))
        } else if v.predefined != 0 {
            State::Factory(v.current[0])
        } else {
            State::User(v.current[0])
        })
    }
    fn stage(&mut self, id: u32, state: State) -> Result<()> {
        let code = unsafe {
            match state {
                State::User(n) => {
                    let mut v = Setting::new(id);
                    v.current[0] = n;
                    (self.set)(self.session, self.profile, &mut v)
                }
                State::Factory(_) => (self.reset)(self.session, self.profile, id),
                State::Inherited(_) => (self.remove)(self.session, self.profile, id),
            }
        };
        check(code)
    }
    fn save(&mut self) -> Result<()> {
        check(unsafe { (self.save)(self.session) })
    }
}
