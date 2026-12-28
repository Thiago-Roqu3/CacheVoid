//! Automatic 3D profiles reuse the same adapter-bound UAC requests and backups
//! as the manual panels. Never send tuning commands or touch discrete GPUs.
use super::{amd::graphics, intel3d};
use crate::{admin, diagnostics::energy::profile::adaptive::Mode, localized as tr};
use std::io;
pub(in crate::performance) struct Profile {
    pub label: String,
    pub details: Vec<String>,
    pub undo: bool,
    pub request: Option<admin::Task>,
}
impl Profile {
    pub(super) fn unavailable(label: String, message: String) -> Self {
        Self {
            label,
            details: vec![message],
            undo: false,
            request: None,
        }
    }
}
pub(in crate::performance) fn scan(
    adapters: &[super::advanced::Device],
    mode: Mode,
    on_ac: bool,
) -> Vec<Profile> {
    let mut profiles = Vec::new();
    for (id, api) in [(0x1002, "AMD ADLX"), (0x8086, "Intel IGCL")] {
        if !adapters.iter().any(|a| a.vendor == id && a.uma) {
            continue;
        }
        let result: io::Result<Vec<_>> = if id == 0x1002 {
            graphics::integrated(mode, on_ac)
        } else {
            intel3d::integrated(mode, on_ac)
        };
        match result {
            Ok(items) if !items.is_empty() => profiles.extend(items),
            other => profiles.push(Profile::unavailable(
                api.into(),
                other.err().map_or_else(
                    || {
                        tr!(
                            "O driver não expôs uma iGPU compatível.",
                            "Driver did not expose a compatible iGPU.",
                            "El controlador no mostró una iGPU compatible."
                        )
                    },
                    |e| e.to_string(),
                ),
            )),
        }
    }
    profiles
}
#[test]
fn no_driver_requests_for_discrete_or_unknown_gpus() {
    let adapters = [(0x8086, false), (0x1002, false), (0x10de, true)].map(|(vendor, uma)| {
        super::advanced::Device {
            label: "test".into(),
            vendor,
            uma,
            luid: [0, 0],
            shared: 0,
        }
    });
    assert!(scan(&adapters, Mode::Performance, true).is_empty());
}
