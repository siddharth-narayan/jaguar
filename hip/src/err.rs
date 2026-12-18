use std::ffi::CStr;

pub use bindings::hipError_t as Error;
use crate::bindings::{self, hipGetErrorName, hipGetErrorString};

impl Error {
    pub(crate) fn into_empty_result(self) -> Result<(), Error> {
        if self != Error::hipSuccess {
            return Err(self)
        }

        return Ok(())
    }

    pub(crate) fn into_result<T>(self, happy: T) -> Result<T, Error> {
        if self != Error::hipSuccess {
            return Err(self)
        }

        return Ok(happy)
    }

    pub fn name(self) -> String {
        let name = unsafe { hipGetErrorName(self) };
        unsafe { CStr::from_ptr(name) }.to_str().unwrap().to_string()
    }

    pub fn description(self) -> String {
        let description = unsafe { hipGetErrorString(self) };
        unsafe { CStr::from_ptr(description) }.to_str().unwrap().to_string()
    }
}