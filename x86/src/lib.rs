#![feature(hint_prefetch)]
#![feature(likely_unlikely)]

use std::alloc::Global;
use std::hint::unlikely;
use parse::brc::BrcTransition;
use parse::brc::HashTable;
use parse::table::ParseTable;
use parse::brc::{HASH_BUCKET_COUNT_SMALL, HASH_BUCKET_COUNT_LARGE};

pub fn brc(
    input: &[u8],
    parse_table: &ParseTable<BrcTransition>,
    absolute_id: usize,
    total_count: usize,
    slice_size: usize
) -> Box<HashTable<HASH_BUCKET_COUNT_SMALL>> {
    let mut hash_table: Box<HashTable<HASH_BUCKET_COUNT_SMALL>> = HashTable::new_in::<Global>(Global);

    // println!("input len {} slice size {} total count {}", input.len(), slice_size, total_count);
    let chunk_size = slice_size * total_count;
    let mut chunk_start = (input.len() - 1) as isize;
    while chunk_start > 0 {
        if let Some(thread_start_pos) = (chunk_start as usize).checked_sub(absolute_id * slice_size) {
            process_chunk(input, thread_start_pos, thread_start_pos.saturating_sub(slice_size), parse_table, &mut hash_table);
        }
    
        chunk_start = chunk_start - chunk_size as isize;

    }

    hash_table
}

#[inline(always)]
fn process_chunk(input: &[u8], start_pos: usize, end_pos: usize, parse_table: &ParseTable<BrcTransition>, hash_table: &mut HashTable<HASH_BUCKET_COUNT_SMALL>) {
    // println!("start {} end {}", start_pos, end_pos);
    let mut pos = start_pos; // Increment to offset bounds check within loop
    let mut state = 0;

    let mut name: u64 = 0;
    let mut current_measurement: i32 = 0;
    loop {
        let current_byte = unsafe { *input.get_unchecked(pos) };
        // println!("state {} pos {} char {:#?}", state, pos, char::from_u32(current_byte as u32).unwrap());

        let action = parse_table.get(state, current_byte);
        if action.update_table() {
            // println!("Updating table");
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