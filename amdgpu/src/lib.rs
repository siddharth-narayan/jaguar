#![allow(rust_analyzer::inactive_code)]
#![cfg(target_arch = "amdgpu")]
#![no_std]
#![feature(stdarch_amdgpu)]
#![feature(abort_immediate)]
#![feature(abi_gpu_kernel)]

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use parse::brc::BrcTransition;
use parse::brc::HashTable;
use core::arch::amdgpu::wavefrontsize;
use core::slice;
use smallvec::SmallVec;
use amdgpu_device_libs::print;
use amdgpu_device_libs::prelude::*;
use parse::table::{ParseTable, TransitionTable};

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
    hash_table: *const HashTable,
    dimensions: *const (Dim, Dim)
) {
    let input = unsafe { core::slice::from_raw_parts(input, input_size as usize) };
    let parse_table = unsafe { &*parse_table };
    let hash_table = unsafe { &*hash_table };
    let dimensions = unsafe { &*dimensions };
    
    println!("Hello world with from wg-id {} wi-id {} absolute {}", workgroup_id_x(), workitem_id_x(), absolute_id(dimensions.1));

    let thread_id = absolute_id(dimensions.1);
    let total_count = (dimensions.0.x * dimensions.1.x) as usize;

    let slice_size = 128;
    let chunk_size = slice_size * total_count;
    let mut chunk_start = (input.len() - 1) as isize;
    while chunk_start > 0 {
        let thread_start_pos = thread_id * slice_size;
        process_chunk(input, thread_start_pos, thread_start_pos - slice_size, parse_table, hash_table);
        chunk_start = chunk_start - chunk_size as isize;
    }
}

#[inline]
fn process_chunk(input: &[u8], start_pos: usize, end_pos: usize, parse_table: &ParseTable<BrcTransition>, hash_table: &HashTable) {
    let mut pos = start_pos + 1; // Increment to offset bounds check within loop
    let mut state = 0;

    let mut key: usize = 0;
    let mut name: u64 = 0;
    let mut current_measurement: i32 = 0;
    loop {
        if pos <= end_pos {
            break;
        }

        pos -= 1;

        let current_byte = unsafe { *input.get_unchecked(pos) };
        let action = unsafe { parse_table.get(state, current_byte) };
        if action.update_table() {
            hash_table.update(key, name, current_measurement as i16);
            key = 0;
            name = 0;
            current_measurement = 0;
        }

        state = action.next();
        current_measurement += (current_byte.wrapping_sub(b'0') as i32) * action.mult_input_by_to_add_current_measurement() as i32;
        current_measurement += -2 * current_measurement * (action.negate_current_measurement() as i32);
        
        key = key.overflowing_add((current_byte * action.mult_input_by_to_hash()) as usize).0;
        name = name.overflowing_add((name.wrapping_mul(254) + current_byte as u64) * action.mult_input_by_to_hash() as u64).0; // I pray this actually works
    }
}