use crate::{Error, bindings::{hipDeviceAttribute_t::hipDeviceAttributeMaxSharedMemoryPerBlock, hipDeviceGet, hipDeviceGetAttribute, hipGetDevice, hipSetDevice}};
pub use crate::bindings::hipDeviceAttribute_t as HIPDeviceAttribute;

pub struct Device(i32);

impl Device {
    pub fn set_default(self) -> Result<(), Error> {
        unsafe { hipSetDevice(self.0) }.into_empty_result()
    }

    pub fn get_attribute(self, attribute: HIPDeviceAttribute) -> Result<i32, Error> {
        let mut out = 0;
        unsafe  { hipDeviceGetAttribute(&raw mut out, attribute, self.0) }.into_result(out)
    }

    pub fn max_shared_mem(self) -> Result<usize, Error> {
        self.get_attribute(hipDeviceAttributeMaxSharedMemoryPerBlock).map(|mem| mem.try_into().unwrap())
    }
}

impl Default for Device {
    fn default() -> Self {
        let mut out = 0;
        unsafe { hipGetDevice(&raw mut out) }.into_result(out).expect("Getting the default HIP device failed");
        Self(out)
    }
}