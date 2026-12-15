use std::{ffi::{CStr, CString, c_void}, ptr::null_mut};

#[allow(non_camel_case_types)]  
#[allow(non_upper_case_globals)]
#[allow(non_snake_case)]
pub mod bindings;

pub mod mem;
pub mod device;

use bindings::{hipError_t, hipFunction_t, hipGetErrorName, hipModuleGetFunctionCount, hipGetErrorString, hipInit, hipModule_t, hipModuleGetFunction, hipModuleLaunchKernel, hipModuleOccupancyMaxPotentialBlockSize, hipModuleUnload, hipStream_t};
pub use bindings::{hipError_t as Error};

use crate::bindings::{hipDeviceAttribute_t::{self, hipDeviceAttributeMaxSharedMemoryPerBlock}, hipDeviceGetAttribute, hipDeviceSynchronize, hipModuleLoadData};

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

#[derive(Clone, Copy, Debug)]
pub struct Dim {
    pub x: u32,
    pub y: u32,
    pub z: u32
}

#[derive(Default, Copy, Clone)]
pub struct Stream(hipStream_t);

pub struct Module (hipModule_t);
impl Module {
    pub fn function_count(&self) -> Result<u32, Error> {
        let mut count = 0;
        let result = unsafe { hipModuleGetFunctionCount(&mut count, self.0) };
        if result == hipError_t::hipSuccess {
            Ok(count)
        } else {
            Err(result)
        }
    }

    pub fn get_function(&self, name: &str) -> Result<Function, Error> {
        let mut function = null_mut();
        
        let result = unsafe { hipModuleGetFunction(&mut function, self.0,  CString::new(name).map_err(|_| Error::hipErrorInvalidValue)?.as_ptr()) };
        if result == hipError_t::hipSuccess {
            Ok(Function(function))
        } else {
            Err(result)
        }
    }

    fn unload(module: hipModule_t) -> Result<(), Error> {
        let result = unsafe { hipModuleUnload(module) };
        if result == hipError_t::hipSuccess {
            Ok(())
        } else {
            Err(result)
        }
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        let _ = Module::unload(self.0);
    }
}

pub struct Function(hipFunction_t);
impl Function {
    pub fn launch(&self, dim: Dim, block_dim: Dim, shared_bytes: u32, kernel_params: *mut *mut ::libc::c_void, extra: *mut *mut ::libc::c_void) -> Result<(), Error> {
        self.launch_stream(dim, block_dim, shared_bytes, kernel_params, extra, Stream::default())
    }
    
    pub fn launch_stream(&self, dim: Dim, block_dim: Dim, shared_bytes: u32, kernel_params: *mut *mut ::libc::c_void, extra: *mut *mut ::libc::c_void, stream: Stream) -> Result<(), Error> {
        let result = unsafe { 
            hipModuleLaunchKernel(
                self.0,
                dim.x,
                dim.y,
                dim.z,
                block_dim.x,
                block_dim.y,
                block_dim.z,
                shared_bytes,
                stream.0,
                kernel_params,
                extra
            )
        };

        if result == Error::hipSuccess {
            Ok(())
        } else {
            Err(result)
        }
    }

    pub fn hip_module_occupancy_max_potential_blocksize(&self, shared_mem: usize) -> Result<(i32, i32), Error> {
        let mut grid_size = 0;
        let mut block_size = 0;

        let error = unsafe { hipModuleOccupancyMaxPotentialBlockSize(&mut grid_size, &mut block_size, self.0, shared_mem, 0) };
        if error != hipError_t::hipSuccess {
            return Err(error)
        }

        return Ok((grid_size, block_size));
    }
}

pub fn hip_init(flags: u32) -> Result<(), Error> {
    let result = unsafe { hipInit(flags) };
    if result == hipError_t::hipSuccess {
        Ok(())
    } else {
        Err(result)
    }
}

pub fn hip_load_module(kernel: &[u8]) -> Result<Module, Error> {
    let mut module = null_mut();
    let error = unsafe { hipModuleLoadData(&mut module, kernel.as_ptr() as *const c_void) };
    if error != hipError_t::hipSuccess {
        return Err(error)
    }

    return Ok(Module(module));
}

pub fn hip_device_sync() -> Result<(), Error> {
    let error = unsafe { hipDeviceSynchronize() };
    if error != hipError_t::hipSuccess {
        return Err(error)
    }

    return Ok(());
}

