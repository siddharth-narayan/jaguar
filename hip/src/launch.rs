use std::{ffi::{CString, c_void}, mem::{self, ManuallyDrop}, ptr::null_mut};

use crate::{Dim, Error, bindings::{hipFunction_t, hipModule_t, hipModuleGetFunction, hipModuleGetFunctionCount, hipModuleLaunchKernel, hipModuleLoadData, hipModuleOccupancyMaxPotentialBlockSize, hipModuleUnload}, stream::Stream};


pub struct Module(pub(crate) hipModule_t);
impl Module {
    pub fn function_count(&self) -> Result<u32, Error> {
        let mut count = 0;
        let result = unsafe { hipModuleGetFunctionCount(&mut count, self.0) };
        if result == Error::hipSuccess {
            Ok(count)
        } else {
            Err(result)
        }
    }

    pub fn get_function(&self, name: &str) -> Result<Function, Error> {
        let mut function = null_mut();
        
        let result = unsafe { hipModuleGetFunction(&mut function, self.0,  CString::new(name).map_err(|_| Error::hipErrorInvalidValue)?.as_ptr()) };
        if result == Error::hipSuccess {
            Ok(Function(function))
        } else {
            Err(result)
        }
    }

    pub fn load(kernel: &[u8]) -> Result<Module, Error> {
        let mut module = null_mut();
        let error = unsafe { hipModuleLoadData(&mut module, kernel.as_ptr() as *const c_void) };
        if error != Error::hipSuccess {
            return Err(error)
        }

        return Ok(Module(module));
    }
    
    pub fn unload(self) -> Result<(), Error> {
        let result = unsafe { hipModuleUnload(self.0) };
        let return_val = if result == Error::hipSuccess {
            Ok(())
        } else {
            Err(result)
        };

        mem::forget(self);

        return_val
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        let copy = unsafe { std::ptr::read(self) };
        let _ = copy.unload();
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
        if error != Error::hipSuccess {
            return Err(error)
        }

        return Ok((grid_size, block_size));
    }
}