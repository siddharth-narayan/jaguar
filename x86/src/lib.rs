#![feature(hint_prefetch)]

use core::slice;
use std::hint::prefetch_read;
use parse::brc::BrcTransition;
use parse::brc::HashTable;
use parse::table::ParseTable;
use std::collections::VecDeque;
use std::vec::Vec;

pub fn brc(
    input: &[u8],
    parse_table: &ParseTable<BrcTransition>,
    hash_table: &HashTable,
    absolute_id: usize,
    total_count: usize,
    slice_size: usize
) {    
    // println!("input len {} slice size {} total count {}", input.len(), slice_size, total_count);
    let chunk_size = slice_size * total_count;
    let mut chunk_start = (input.len() - 1) as isize;
    while chunk_start > 0 {
        if let Some(thread_start_pos) = (chunk_start as usize).checked_sub(absolute_id * slice_size) {
            process_chunk(input, thread_start_pos, thread_start_pos.saturating_sub(slice_size), parse_table, hash_table);
        }
    
        chunk_start = chunk_start - chunk_size as isize;

    }
}

#[inline(always)]
fn process_chunk(input: &[u8], start_pos: usize, end_pos: usize, parse_table: &ParseTable<BrcTransition>, hash_table: &HashTable) {
    // println!("start {} end {}", start_pos, end_pos);
    let mut pos = start_pos; // Increment to offset bounds check within loop
    let mut state = 0;

    let mut key: usize = 0;
    let mut name: u64 = 0;
    let mut current_measurement: i32 = 0;
    loop {
        let current_byte = unsafe { *input.get_unchecked(pos) };
        // println!("state {} pos {} char {:#?}", state, pos, char::from_u32(current_byte as u32).unwrap());

        let action = parse_table.get(state, current_byte);
        if action.update_table() {
            // println!("Updating table");
            hash_table.update(key, name, current_measurement as i16);
            key = 0;
            name = 0;
            current_measurement = 0;

            if pos <= end_pos {
                break;
            }
        }

        state = action.next();
        current_measurement += (current_byte.wrapping_sub(b'0') as i32) * action.mult_input_by_to_add_current_measurement() as i32;
        current_measurement += -2 * current_measurement * (action.negate_current_measurement() as i32);
        
        key = key.overflowing_add((current_byte * action.mult_input_by_to_hash()) as usize).0;
        name = name.overflowing_add((name.wrapping_mul(255) + current_byte as u64) * action.mult_input_by_to_hash() as u64).0; // I pray this actually works
    
        pos = pos.saturating_sub(1);

    }
}