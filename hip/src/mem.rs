use std::alloc::{AllocError, Allocator};
use std::ops::Deref;
use std::ptr::{NonNull, null_mut};
use crate::{Error, Stream};

use crate::bindings::hipError_t;
use crate::bindings::{hipFree, hipMalloc, hipMallocManaged, hipMemAdvise_v2, hipMemAttachHost, hipMemPrefetchAsync_v2};



pub mod ptr {
    use crate::Error;
    use crate::bindings::{hipMemcpy, hipMemcpyKind};
    
    pub unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize, kind: hipMemcpyKind) -> Result<(), Error> {
        let err = unsafe { hipMemcpy(dst as _, src as _, count * size_of::<T>(), kind) };
        if err != Error::hipSuccess {
            return Err(err)
        }

        return Ok(())
    }
}







#[derive(Clone, Copy, Default)]
pub struct HIPAllocator;
impl HIPAllocator {
    pub fn new() -> HIPAllocator {
        HIPAllocator
    }
}

unsafe impl Allocator for HIPAllocator {
    fn allocate(&self, layout: std::alloc::Layout) -> Result<std::ptr::NonNull<[u8]>, std::alloc::AllocError> {
        let mut ptr: *mut u8 = null_mut();
        let result = unsafe { hipMalloc(&raw mut ptr as _, layout.size()) };

        if ptr.is_null() {
            return Err(AllocError)
        }

        let slice = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
        Ok(NonNull::from_ref(slice))
    }

    unsafe fn deallocate(&self, ptr: std::ptr::NonNull<u8>, layout: std::alloc::Layout) {
        _ = unsafe { hipFree(ptr.as_ptr() as _) }
    }
}

#[derive(Clone, Copy, Default)]
pub struct HIPManagedAllocator();
impl HIPManagedAllocator {
    pub fn new() -> HIPManagedAllocator {
        HIPManagedAllocator()
    }
}

unsafe impl Allocator for HIPManagedAllocator {
    fn allocate(&self, layout: std::alloc::Layout) -> Result<std::ptr::NonNull<[u8]>, std::alloc::AllocError> {
        let mut ptr: *mut u8 = null_mut();
        let result = unsafe { hipMallocManaged(&raw mut ptr as _, layout.size(), hipMemAttachHost) };

        if ptr.is_null() {
            return Err(AllocError)
        }

        let slice = unsafe { std::slice::from_raw_parts(ptr, layout.size()) };
        Ok(NonNull::from_ref(slice))
    }

    unsafe fn deallocate(&self, ptr: std::ptr::NonNull<u8>, layout: std::alloc::Layout) {
        _ = unsafe { hipFree(ptr.as_ptr() as _) }
    }
}

///////////////////////////////////////////////////////////////////////////////////////
//////////////////////////////////// Advise ///////////////////////////////////////////
///////////////////////////////////////////////////////////////////////////////////////

pub use crate::bindings::hipMemoryAdvise as HIPMemoryAdvice;
pub trait HIPMemAdvise {
    fn advise(&self, advice: HIPMemoryAdvice, location: HIPMemoryLocation);
}

impl<T> HIPMemAdvise for *const T {
    fn advise(&self, advice: HIPMemoryAdvice, location: HIPMemoryLocation) {
        unsafe {
            hipMemAdvise_v2(*self as _, size_of::<T>(), advice, location);
        }
    }
}

impl<T> HIPMemAdvise for *mut T {
    fn advise(&self, advice: HIPMemoryAdvice, location: HIPMemoryLocation) {
        unsafe {
            hipMemAdvise_v2(*self as _, size_of::<T>(), advice, location);
        }
    }
}

///////////////////////////////////////////////////////////////////////////////////////
//////////////////////////////////// Prefetch /////////////////////////////////////////
///////////////////////////////////////////////////////////////////////////////////////

pub use crate::bindings::hipMemLocation as HIPMemoryLocation;
pub trait HIPMemPrefetch<T: ?Sized> {
    fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error>;
    fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error>;
}

pub trait HIPMemPrefetchRaw {
    fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error>;
    fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error>;
}

pub trait HIPMemPrefetchSize {
    fn prefetch_size(&self, location: HIPMemoryLocation, size: usize) -> Result<(), Error>;
    fn prefetch_size_ext(&self, location: HIPMemoryLocation, size: usize, stream: Stream) -> Result<Stream, Error>;
}

impl<T: ?Sized, U: Deref<Target = T>>  HIPMemPrefetch<T> for U {
    fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error> {
        self.prefetch_ext(location, Stream(null_mut())).map(|_| {})
    }

    fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error> {
        let err = unsafe { hipMemPrefetchAsync_v2(&**self as *const T as _, core::mem::size_of_val(&**self), location, 0, stream.0) };
        
        if err != hipError_t::hipSuccess {
            return Err(err)
        }

        return Ok(stream)
    }
}

// impl<T: ?Sized> HIPMemPrefetch for &mut T {
//     fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error> {
//         self.prefetch_ext(location, Stream(null_mut())).map(|_| {})
//     }

//     fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error> {
//         let err = unsafe { hipMemPrefetchAsync_v2(*self as *const T as _, core::mem::size_of_val(*self), location, 0, stream.0) };
        
//         if err != hipError_t::hipSuccess {
//             return Err(err)
//         }

//         return Ok(stream)
//     }
// }

impl<T: Sized> HIPMemPrefetchRaw for *const T {
    fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error> {
        self.prefetch_ext(location, Stream(null_mut())).map(|_| {})
    }

    fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error> {
        let err = unsafe { hipMemPrefetchAsync_v2(*self as *const T as _, core::mem::size_of::<T>(), location, 0, stream.0) };
        
        if err != hipError_t::hipSuccess {
            return Err(err)
        }

        return Ok(stream)
    }
}

impl<T: Sized> HIPMemPrefetchRaw for *mut T {
    fn prefetch(&self, location: HIPMemoryLocation) -> Result<(), Error> {
        self.prefetch_ext(location, Stream(null_mut())).map(|_| {})
    }

    fn prefetch_ext(&self, location: HIPMemoryLocation, stream: Stream) -> Result<Stream, Error> {
        let err = unsafe { hipMemPrefetchAsync_v2(*self as *const T as _, core::mem::size_of::<T>(), location, 0, stream.0) };
        
        if err != hipError_t::hipSuccess {
            return Err(err)
        }

        return Ok(stream)
    }
}

impl<T: ?Sized> HIPMemPrefetchSize for *const T {
    fn prefetch_size(&self, location: HIPMemoryLocation, size: usize) -> Result<(), Error> {
        self.prefetch_size_ext(location, size, Stream(null_mut())).map(|_| {})
    }

    fn prefetch_size_ext(&self, location: HIPMemoryLocation, size: usize, stream: Stream) -> Result<Stream, Error> {
        let err = unsafe { hipMemPrefetchAsync_v2(*self as *const T as _, size, location, 0, stream.0) };
        
        if err != hipError_t::hipSuccess {
            return Err(err)
        }

        return Ok(stream)
    }
}

impl<T: ?Sized> HIPMemPrefetchSize for *mut T {
    fn prefetch_size(&self, location: HIPMemoryLocation, size: usize) -> Result<(), Error> {
        self.prefetch_size_ext(location, size, Stream(null_mut())).map(|_| {})
    }

    fn prefetch_size_ext(&self, location: HIPMemoryLocation, size: usize, stream: Stream) -> Result<Stream, Error> {
        let err = unsafe { hipMemPrefetchAsync_v2(*self as *const T as _, size, location, 0, stream.0) };
        
        if err != hipError_t::hipSuccess {
            return Err(err)
        }

        return Ok(stream)
    }
}