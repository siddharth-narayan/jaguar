#![feature(allocator_ext)]

use parse::brc::{HASH_BUCKET_COUNT_LARGE, HASH_BUCKET_COUNT_SMALL};
use std::{alloc::{Global, System}, ffi::c_void, fs::File, io::Read, mem, ptr::null_mut, sync::{Arc, Mutex, mpsc}, thread::{self, sleep}, time::{Duration, SystemTime}};
use hip::{Dim, Error, device::Device, hip_device_sync, hip_init, hip_load_module, mem::{HIPAllocator, HIPManagedAllocator}};
use parse::{brc::{BrcTransition, HashTable, STATES}, table::ParseTable};
use x86::brc;

static KERNEL: &[u8] = include_bytes!("jaguar_amdgpu.elf");

pub fn main() {
    let mut text = Vec::new();
    text.push('\n' as u8); // IMPORTANT! Without this, the first processor will continue backwards beyond the buffer

    let mut file = File::open("example-10.txt").unwrap();
    // let mut file = File::open("example-100K.txt").unwrap();
    file.read_to_end(&mut text).expect("Failed to read file");
    
    println!("Finished reading file");
    let parse_table = Box::new(ParseTable::new(STATES));

    // cpu(&text, &parse_table, 16, 128);

    // if let Err(e) = gpu(&text, &parse_table, Dim { x: 64, y: 1, z: 1 }, Dim { x: 1024, y: 1, z: 1 }) {
    if let Err(e) = gpu(&text, &parse_table, Dim { x: 1, y: 1, z: 1 }, Dim { x: 1, y: 1, z: 1 }) {
        println!("GPU error: [{}] {}", e.name(), e.description());
    }

    text.leak();
}

fn gpu(text: &[u8], parse_table: &ParseTable<BrcTransition>, dim: Dim, block_dim: Dim) -> Result<(), Error> {
    let time = SystemTime::now();
    hip_init(0)?;
    let module = hip_load_module(KERNEL)?;
    let kernel = module.get_function("brc")?;

    // TEXT
    let mut gpu_text = Vec::new_in(HIPManagedAllocator);
    gpu_text.reserve(text.len());
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), gpu_text.as_mut_ptr(), text.len()) };

    // HASH TABLE
    let hash_table: Box<HashTable<HASH_BUCKET_COUNT_LARGE>, HIPManagedAllocator> = HashTable::new_in(HIPManagedAllocator);

    // PARSE TABLE
    let mut parse_table_gpu: Box<ParseTable<_>, HIPManagedAllocator> = unsafe { Box::new_uninit_in(HIPManagedAllocator).assume_init() };
    unsafe { std::ptr::copy_nonoverlapping(parse_table, Box::as_mut_ptr(&mut parse_table_gpu), 1) }

    // DIMENSIONS
    let dimensions = Box::new_in((dim, block_dim), HIPManagedAllocator);

    let mut text_ptr  = gpu_text.as_ptr();
    let mut text_len  = gpu_text.len() as u64;
    let mut parse_ptr = Box::as_ptr(&parse_table_gpu);
    let mut hash_ptr  = Box::as_ptr(&hash_table);
    let mut dims_ptr  = Box::as_ptr(&dimensions);

    let mut args: [*mut c_void; 5] = [
        &mut text_ptr  as *mut _ as *mut c_void,
        &mut text_len  as *mut _ as *mut c_void,
        &mut parse_ptr as *mut _ as *mut c_void,
        &mut hash_ptr  as *mut _ as *mut c_void,
        &mut dims_ptr  as *mut _ as *mut c_void,
    ];

    assert!(size_of::<HashTable<HASH_BUCKET_COUNT_SMALL>>() <= Device::default().max_shared_mem().unwrap());
    kernel.launch(dim, block_dim, size_of::<HashTable<HASH_BUCKET_COUNT_SMALL>>() as u32, args.as_mut_ptr(), null_mut())?;

    hip_device_sync()?;

    // println!("Results: {:#?} ({}ms)", hash_table, time.elapsed().unwrap().as_millis());

    drop(hash_table);
    drop(parse_table_gpu);
    drop(gpu_text);
    drop(dimensions);


    return Ok(())
}

fn cpu(text: &Vec<u8>, parse_table: &ParseTable<BrcTransition>, count: usize, slice_size: usize) {
    let time: SystemTime = SystemTime::now();

    let mut table: Arc<Mutex<Box<HashTable<HASH_BUCKET_COUNT_LARGE>>>> = Arc::new(Mutex::new(HashTable::new_in(Global)));
    thread::scope(|s| {
        // let text = &text;
        // let parse_table = &parse_table;
        // let hash_table = &hash_table;
        let (tx, rx) = mpsc::channel();
        for t in 0..count {
            let tx = tx.clone();
            let table = table.clone();
            s.spawn(move || {
                tx.send(brc(text, parse_table, t, count, slice_size, table.clone()));
                drop(tx)
            });
        }

        drop(tx);
    });

    println!("Results: {:#?} ({}ms)", table, time.elapsed().unwrap().as_millis());
}