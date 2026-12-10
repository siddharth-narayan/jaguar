#![feature(allocator_ext)]

use parse::brc::HASH_BUCKET_COUNT_LARGE;
use std::{alloc::{Global, System}, ffi::c_void, fs::File, io::Read, mem, ptr::null_mut, sync::mpsc, thread::{self, sleep}, time::{Duration, SystemTime}};
use hip::{Dim, Error, hip_device_sync, hip_init, hip_load_module, mem::HIPAllocator};
use parse::{brc::{BrcTransition, HashTable, STATES}, table::ParseTable};
use x86::brc;

static KERNEL: &[u8] = include_bytes!("jaguar_amdgpu.elf");

pub fn main() {
    let mut text = Vec::new();
    text.push('\n' as u8); // IMPORTANT! Without this, the first processor will continue backwards beyond the buffer

    let mut file = File::open("example-100K.txt").unwrap();
    file.read_to_end(&mut text).expect("Failed to read file");
    
    println!("Finished reading file");
    let parse_table = Box::new(ParseTable::new(STATES));

    // cpu(&text, &parse_table, 16, 128);

    if let Err(e) = gpu(&text, &parse_table, Dim { x: 64, y: 1, z: 1 }, Dim { x: 1024, y: 1, z: 1 }) {
        println!("GPU error: [{}] {}", e.name(), e.description());
    }

    text.leak();
}

fn gpu(text: &[u8], parse_table: &ParseTable<BrcTransition>, dim: Dim, block_dim: Dim) -> Result<(), Error> {
    let time = SystemTime::now();
    hip_init(0)?;
    let module = hip_load_module(KERNEL)?;
    let kernel = module.get_function("brc")?;

    let mut hash_table: Box<HashTable<HASH_BUCKET_COUNT_LARGE>> = HashTable::new_in(Global);
    // println!("max pot: {:#?}", kernel.hip_module_occupancy_max_potential_blocksize(0)?);

    // TEXT
    let mut gpu_text: Box<Vec<u8, HIPAllocator>, HIPAllocator> = Box::new_in(Vec::new_in(HIPAllocator), HIPAllocator);
    gpu_text.reserve(text.len());
    unsafe {
        hip::mem::ptr::copy_nonoverlapping(text.as_ptr(), gpu_text.as_mut_ptr(), text.len(), hip::bindings::hipMemcpyKind::hipMemcpyHostToDevice)?;
        gpu_text.set_len(text.len())
    };

    // HASH TABLE
    let mut hash_table_gpu: Box<HashTable<HASH_BUCKET_COUNT_LARGE>, HIPAllocator> = unsafe { Box::new_uninit_in(HIPAllocator).assume_init() };
    unsafe {
        hip::mem::ptr::copy_nonoverlapping(Box::as_ptr(&hash_table), Box::as_mut_ptr(&mut hash_table_gpu), 1, hip::bindings::hipMemcpyKind::hipMemcpyHostToDevice)?;
    };

    // PARSE TABLE
    let mut parse_table_gpu: Box<ParseTable<_>, HIPAllocator> = unsafe { Box::new_uninit_in(HIPAllocator).assume_init() };
    unsafe {
        hip::mem::ptr::copy_nonoverlapping(parse_table, Box::as_mut_ptr(&mut parse_table_gpu), 1, hip::bindings::hipMemcpyKind::hipMemcpyHostToDevice)?;
    }

    // DIMENSIONS
    let dimensions = (dim, block_dim);
    let mut dimensions_gpu: Box<(Dim, Dim), HIPAllocator> = unsafe { Box::new_uninit_in(HIPAllocator).assume_init() };
    unsafe {
        hip::mem::ptr::copy_nonoverlapping(&dimensions, Box::as_mut_ptr(&mut dimensions_gpu), 1, hip::bindings::hipMemcpyKind::hipMemcpyHostToDevice)?;
    }

    let mut text_ptr  = gpu_text.as_ptr();
    let mut text_len  = gpu_text.len() as u64;
    let mut parse_ptr = Box::as_ptr(&parse_table_gpu);
    let mut hash_ptr  = Box::as_ptr(&hash_table_gpu);
    let mut dims_ptr  = Box::as_ptr(&dimensions_gpu);

    let mut args: [*mut c_void; 5] = [
        &mut text_ptr  as *mut _ as *mut c_void,
        &mut text_len  as *mut _ as *mut c_void,
        &mut parse_ptr as *mut _ as *mut c_void,
        &mut hash_ptr  as *mut _ as *mut c_void,
        &mut dims_ptr  as *mut _ as *mut c_void,
    ];

    kernel.launch(dim, block_dim, 0, args.as_mut_ptr(), null_mut())?;

    hip_device_sync()?;

    unsafe {
        hip::mem::ptr::copy_nonoverlapping(Box::as_ptr(&hash_table_gpu), Box::as_mut_ptr(&mut hash_table), 1, hip::bindings::hipMemcpyKind::hipMemcpyDeviceToHost)?;
    }

    drop(hash_table_gpu);
    drop(dimensions_gpu);
    drop(parse_table_gpu);
    drop(gpu_text);

    println!("Results: {:#?} ({}ms)", hash_table, time.elapsed().unwrap().as_millis());

    return Ok(())
}

fn cpu(text: &Vec<u8>, parse_table: &ParseTable<BrcTransition>, count: usize, slice_size: usize) {
    let time: SystemTime = SystemTime::now();

    let mut table: Box<HashTable<HASH_BUCKET_COUNT_LARGE>> = HashTable::new_in(Global);
    thread::scope(|s| {
        // let text = &text;
        // let parse_table = &parse_table;
        // let hash_table = &hash_table;
        let (tx, rx) = mpsc::channel();
        for t in 0..count {
            let tx = tx.clone();
            s.spawn(move || {
                tx.send(brc(text, parse_table, t, count, slice_size));
                drop(tx)
            });
        }

        drop(tx);

        while let Ok(new_table) = rx.recv() {
            table.extend(&new_table);
            Box::leak(new_table);
        }
    });

    println!("Results: {:#?} ({}ms)", table, time.elapsed().unwrap().as_millis());
}