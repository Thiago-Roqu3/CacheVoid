use super::*;
use std::ffi::c_void;
type Handle = *mut c_void;
#[repr(C)]
struct Identity {
    version: u64,
    device: u32,
    subsystem: u32,
    address: u32,
    integrated: u32,
    name: [u8; 100],
}
const _: () =
    assert!(size_of::<Identity>() == 128 && size_of::<Cap>() == 32 && size_of::<Setting>() == 8);
unsafe extern "C" {
    fn tr3d_open(index: u32, total: *mut u32, out: *mut Identity) -> Handle;
    fn tr3d_close(h: Handle);
    fn tr3d_rebar(h: Handle) -> i32;
    fn tr3d_cap(h: Handle, id: u32, out: *mut Cap) -> i32;
    fn tr3d_access(h: Handle, id: u32, write: i32, value: *mut Setting) -> i32;
}
pub(super) struct Session {
    h: Handle,
    pub adapter: Adapter,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe { tr3d_close(self.h) }
    }
}
impl Session {
    pub fn rebar(&self) -> Option<bool> {
        match unsafe { tr3d_rebar(self.h) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    pub fn enumerate() -> impl Iterator<Item = Self> {
        let mut count = 1;
        (0..16).filter_map(move |index| {
            if index >= count {
                return None;
            }
            // All fields in Identity are integers.
            let mut info: Identity = unsafe { std::mem::zeroed() };
            let h = unsafe { tr3d_open(index, &mut count, &mut info) };
            if h.is_null() {
                return None;
            }
            let name =
                String::from_utf8_lossy(info.name.split(|&x| x == 0).next().unwrap_or_default())
                    .trim()
                    .to_owned();
            let session = Self {
                h,
                adapter: Adapter {
                    version: info.version,
                    device: info.device,
                    subsystem: info.subsystem,
                    address: info.address,
                    integrated: info.integrated != 0,
                    name,
                },
            };
            (!session.adapter.name.is_empty()
                && !session.adapter.name.chars().any(char::is_control))
            .then_some(session)
        })
    }
    pub fn find(adapter: &Adapter) -> Result<Self> {
        Self::enumerate()
            .find(|s| s.adapter == *adapter)
            .ok_or_else(conflict)
    }
    fn cap(&self, id: u32) -> Result<Cap> {
        let mut cap = Cap::default();
        if unsafe { tr3d_cap(self.h, id, &mut cap) } != 1 {
            return Err(conflict());
        }
        Ok(cap)
    }
    pub fn rows(&self) -> Rows {
        IDS.map(|id| {
            let cap = self.cap(id).ok()?;
            let current = self.read(id).ok()?;
            cap.accepts(id, current).then_some(Row { cap, current })
        })
    }
}
impl Driver<Setting> for Session {
    fn read(&self, id: u32) -> Result<Setting> {
        let mut value = Setting::default();
        if unsafe { tr3d_access(self.h, id, 0, &mut value) } != 1 {
            return Err(conflict());
        }
        Ok(value)
    }
    fn write(&mut self, id: u32, mut value: Setting) -> Result<()> {
        // Recheck on this session, including for recovery after a partial write.
        let cap = self.cap(id)?;
        if !cap.accepts(id, value) {
            return Err(conflict());
        }
        let mut conflicts = cap.conflicts;
        for peer in IDS {
            if conflicts & (1u64 << peer) != 0 && !self.read(peer)?.active(peer) {
                conflicts &= !(1u64 << peer);
            }
        }
        if conflicts != 0 {
            return Err(conflict());
        }
        if unsafe { tr3d_access(self.h, id, 1, &mut value) } != 1 {
            return Err(Error::other(tr!(
                "A Intel recusou o ajuste de {}.",
                "Intel rejected the {} setting.",
                "Intel rechazó el ajuste de {}.",
                title(id)
            )));
        }
        Ok(())
    }
}
