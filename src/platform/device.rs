use super::wide;
use std::mem::zeroed;
use std::ptr::from_mut;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};
use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_PowerData;
use windows_sys::Win32::System::Power::{PlatformRoleMobile, PowerDeterminePlatformRole, PowerDeviceD3, CM_POWER_DATA};

pub fn is_laptop() -> bool {
    unsafe { PowerDeterminePlatformRole() == PlatformRoleMobile }
}

pub struct Device(u32);

impl Device {
    pub fn from_registry_path(path: &str) -> Option<Self> {
        let id = wide(instance_id(path)?);
        let mut node = 0;
        let result = unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
        (result == CR_SUCCESS).then_some(Device(node))
    }

    pub fn is_asleep(&self) -> bool {
        let mut power: CM_POWER_DATA = unsafe { zeroed() };
        let (mut kind, mut size) = (0, size_of::<CM_POWER_DATA>() as u32);
        let result = unsafe {
            CM_Get_DevNode_PropertyW(
                self.0,
                &DEVPKEY_Device_PowerData,
                &mut kind,
                from_mut(&mut power).cast(),
                &mut size,
                0,
            )
        };
        result == CR_SUCCESS && power.PD_MostRecentPowerState == PowerDeviceD3
    }
}

fn instance_id(registry_path: &str) -> Option<&str> {
    let (_, id) = registry_path.split_once(r"\Enum\")?;
    Some(id.trim_end_matches(r"\Device Parameters"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registry_path_names_the_device() {
        let path = r"\REGISTRY\MACHINE\SYSTEM\ControlSet001\Enum\PCI\VEN_10DE&DEV_249D\4&1200&0&0008\Device Parameters";
        assert_eq!(instance_id(path), Some(r"PCI\VEN_10DE&DEV_249D\4&1200&0&0008"));
        assert_eq!(instance_id(r"\REGISTRY\MACHINE\SYSTEM"), None);
    }
}
