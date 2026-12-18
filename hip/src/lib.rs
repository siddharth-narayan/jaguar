#[allow(non_camel_case_types)]  
#[allow(non_upper_case_globals)]
#[allow(non_snake_case)]
pub mod bindings;

mod reexport;
pub use reexport::*;

use crate::{bindings::{hipDeviceSynchronize, hipInit}};

pub mod err;
pub mod mem;
pub mod stream;
pub mod device;
pub mod launch;

#[derive(Clone, Copy, Debug)]
pub struct Dim {
    pub x: u32,
    pub y: u32,
    pub z: u32
}

pub fn hip_init(flags: u32) -> Result<(), Error> {
    let result = unsafe { hipInit(flags) };
    if result == Error::hipSuccess {
        Ok(())
    } else {
        Err(result)
    }
}

pub fn hip_device_sync() -> Result<(), Error> {
    let error = unsafe { hipDeviceSynchronize() };
    if error != Error::hipSuccess {
        return Err(error)
    }

    return Ok(());
}

