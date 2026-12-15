#![feature(core_intrinsics)]
#![feature(gpu_intrinsics)]
#![feature(gpu_launch_sized_workgroup_mem)]
#![feature(likely_unlikely)]
#![allow(rust_analyzer::inactive_code)]
#![cfg(target_arch = "amdgpu")]
#![no_std]
#![feature(stdarch_amdgpu)]
#![feature(abort_immediate)]
#![feature(abi_gpu_kernel)]
use alloc::boxed::Box;
extern crate alloc;
use core::hint::unlikely;
use alloc::collections::VecDeque;
use alloc::alloc::Global;
use alloc::vec::Vec;
use parse::brc::BrcTransition;
use parse::brc::HashTable;
use core::intrinsics::gpu::gpu_launch_sized_workgroup_mem;
use core::arch::amdgpu::wavefrontsize;
use core::slice;
use smallvec::SmallVec;
use amdgpu_device_libs::print;
use amdgpu_device_libs::prelude::*;
use parse::table::{ParseTable, TransitionTable};
use parse::brc::HASH_BUCKET_COUNT_SMALL;
use parse::brc::HASH_BUCKET_COUNT_LARGE;

#[derive(Clone, Copy, Debug)]
pub struct Dim {
    pub x: u32,
    pub y: u32,
    pub z: u32
}

fn absolute_id(blockdim: Dim) -> usize {
    (workgroup_id_x() as usize * blockdim.x as usize) + workitem_id_x() as usize
}

#[unsafe(no_mangle)]
pub extern "gpu-kernel" fn brc(
    input: *const u8,
    input_size: u64,
    parse_table: *const ParseTable<BrcTransition>,
    outer_hash_table: *mut HashTable<HASH_BUCKET_COUNT_LARGE>,
    dimensions: *const (Dim, Dim)
) {
    let input = unsafe { core::slice::from_raw_parts(input, input_size as usize) };
    let parse_table = unsafe { &*parse_table };
    let outer_hash_table = unsafe { &mut *outer_hash_table };
    let dimensions = unsafe { &*dimensions };
    
    println!("Hello world with from wg-id {} wi-id {} absolute {}", workgroup_id_x(), workitem_id_x(), absolute_id(dimensions.1));
    println!("input ptr: {:#?} size: {}, dimensions: ({:#?})", input.as_ptr(), input.len(), dimensions);
    let thread_id = absolute_id(dimensions.1);
    let total_count = (dimensions.0.x * dimensions.1.x) as usize;

    let slice_size = 128;
    let chunk_size = slice_size * total_count;

    let mut hash_table = unsafe { &mut *gpu_launch_sized_workgroup_mem::<HashTable<HASH_BUCKET_COUNT_SMALL>>() };
    // let mut hash_table: Box<HashTable<HASH_BUCKET_COUNT_SMALL>> = HashTable::new_in::<Global>(Global);

    // println!("input len {} slice size {} total count {}", input.len(), slice_size, total_count);
    let chunk_size = slice_size * total_count;
    let mut chunk_start = (input.len() - 1) as isize;
    while chunk_start > 0 {
        if let Some(thread_start_pos) = (chunk_start as usize).checked_sub(thread_id * slice_size) {
            process_chunk(input, thread_start_pos, thread_start_pos.saturating_sub(slice_size), parse_table, &mut hash_table);
        }
    
        chunk_start = chunk_start - chunk_size as isize;

    }

    outer_hash_table.extend(&hash_table)
}

#[inline(always)]
fn process_chunk(input: &[u8], start_pos: usize, end_pos: usize, parse_table: &ParseTable<BrcTransition>, hash_table: &mut HashTable<HASH_BUCKET_COUNT_SMALL>) {
    let mut pos = start_pos; // Increment to offset bounds check within loop
    let mut state = 0;

    let mut name: u64 = 0;
    let mut current_measurement: i32 = 0;
    loop {
        let current_byte = unsafe { *input.get_unchecked(pos) };
        let action = parse_table.get(state, current_byte);
        if action.update_table() {
            println!("updating table with name {}", name);
            hash_table.update(name, current_measurement as i16);
            name = 0;
            current_measurement = 0;

            if unlikely(pos <= end_pos) {
                break;
            }
        }

        state = action.next();
        current_measurement += (current_byte.wrapping_sub(b'0') as i32) * action.mult_input_by_to_add_current_measurement() as i32;
        current_measurement += -2 * current_measurement * (action.negate_current_measurement() as i32);
        
        name = name.wrapping_add((name.wrapping_mul(255) + current_byte as u64) * action.mult_input_by_to_hash() as u64); // I pray this actually works
        pos = pos.saturating_sub(1);
    }
}