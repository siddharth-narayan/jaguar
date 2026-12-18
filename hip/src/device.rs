use std::ptr::null_mut;

use crate::{err::Error, HIPDeviceAttribute, bindings::{hipDeviceAttribute_t::hipDeviceAttributeMaxSharedMemoryPerBlock, hipDeviceGet, hipDeviceGetAttribute, hipDeviceReset, hipGetDevice, hipSetDevice}};

pub struct Device(pub(crate) i32);

impl Device {
    pub fn current_device() -> Result<Device, Error> {
        let mut device = 0;
        let error = unsafe { hipGetDevice(&raw mut device) };
        error.into_result(Device(device))
    }

    pub fn set_default(&self) -> Result<(), Error> {
        unsafe { hipSetDevice(self.0) }.into_empty_result()
    }
    
    pub fn make_default(&self) -> Result<(), Error> {
        unsafe { hipSetDevice(self.0) }.into_empty_result()
    }

    pub fn get_attribute(&self, attribute: HIPDeviceAttribute) -> Result<i32, Error> {
        let mut out = 0;
        unsafe  { hipDeviceGetAttribute(&raw mut out, attribute, self.0) }.into_result(out)
    }

    pub fn max_shared_mem(&self) -> Result<usize, Error> {
        self.get_attribute(hipDeviceAttributeMaxSharedMemoryPerBlock).map(|mem| mem.try_into().unwrap())
    }

    pub fn reset(&self) -> Result<(), Error> {
        let old_device = Device::current_device()?;

        let _ = self.set_default()?;
        let result = unsafe { hipDeviceReset() }.into_result(());
        old_device.set_default()?;

        return result
    }
}

impl Default for Device {
    fn default() -> Self {
        let mut out = 0;
        unsafe { hipGetDevice(&raw mut out) }.into_result(out).expect("Getting the default HIP device failed");
        Self(out)
    }
}