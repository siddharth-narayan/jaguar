use std::ptr::null_mut;

use crate::bindings::{self, hipStream_t};
use crate::{Error, Event};
use crate::device::Device;

pub struct Stream(pub(crate) hipStream_t);

impl Stream {
    pub fn create() -> Result<Stream, Error> {
        Stream::create_ext(bindings::hipStreamDefault, 0)
    }

    pub fn create_async() -> Result<Stream, Error> {
        Stream::create_ext(bindings::hipStreamNonBlocking, 0)
    }

    pub fn create_ext(flags: u32, priority: i32) -> Result<Stream, Error> {
        let mut stream = null_mut();
        unsafe {
            bindings::hipStreamCreateWithPriority(&raw mut stream, flags, priority).into_result(Stream(stream))
        }
    }

    pub fn sync(&self) -> Result<(), Error> {
        unsafe { bindings::hipStreamSynchronize(self.0).into_result(()) }
    }

    pub fn device(&self) -> Result<Device, Error> {
        let mut dev = 0;
        unsafe { 
            bindings::hipStreamGetDevice(self.0, &raw mut dev).into_result(Device(dev))
        }
    }

    pub fn wait_event(&self, event: Event, flags: u32) {
        unsafe {
            bindings::hipStreamWaitEvent(self.0, event, flags);
        }
    }

    pub fn destroy(self) -> Result<(), Error> {
        unsafe { bindings::hipStreamDestroy(self.0).into_result(()) }
    }
}

impl Default for Stream {
    fn default() -> Self {
        Stream(null_mut())
    }
}