
use core::{alloc::Allocator, sync::atomic::{Atomic, Ordering::{Relaxed, SeqCst}}};

use alloc::{boxed::Box, format, vec::Vec};
use alloc::fmt::Debug;
use crate::table::{FAIL, ParseTable, TransitionTable, UNCALL, ZeroedDefault};

const HASH_BUCKET_COUNT: usize = 2usize.pow(19);

#[repr(C)]
pub struct HashEntry {
    // taken: Atomic<bool>,
    name: Atomic<u64>,
    min: Atomic<i16>,
    max: Atomic<i16>,
    total: Atomic<i32>,
    station_count: Atomic<u32>
}

impl HashEntry {
    #[inline(always)]
    pub fn update(&self, measurement: i16) {
        self.min.fetch_min(measurement, Relaxed);
        self.max.fetch_max(measurement, Relaxed);
        self.total.fetch_add(measurement as i32, Relaxed);
        self.station_count.fetch_add(1, Relaxed);
    }
}

impl Debug for HashEntry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let name = self.name.load(core::sync::atomic::Ordering::Relaxed);
        let bytes = name.to_le_bytes();
        // let str =  str::from_utf8(&bytes).unwrap();

        f.debug_struct("HashEntry")
            .field("name", &format!("{} ({})", name, str::from_utf8(&bytes).unwrap_or("Weird didnt work bruh")))
            .field("min", &self.min)
            .field("max", &self.max)
            .field("total", &self.total)
            .field("station_count", &self.station_count)
            .finish()
    }
}
#[repr(C)]
pub struct HashTable {
    inner: [HashEntry; HASH_BUCKET_COUNT]
}

impl HashTable {
    pub fn new_in<A: Allocator>(allocator: A) -> Box<HashTable, A> {
        // Safe because zeroed HashTable is valid
        let mut table = unsafe { Box::<HashTable, A>::new_zeroed_in(allocator).assume_init() };
        for entry in &mut table.inner {
            entry.min = 999i16.into();
            entry.max = (-999i16).into();
        }

        table
    }

    #[inline(always)]
    pub fn update(&self, mut key: usize, name: u64, measurement: i16) {
        // println!("update for key {}", key);
        key = key % HASH_BUCKET_COUNT;

        while 
            let entry = unsafe { self.inner.get_unchecked(key) } 
            && let current = entry.name.load(SeqCst)
            && current != name
            && (
                current != 0 || 
                entry.name.compare_exchange(0, name, SeqCst, SeqCst)
                    .is_err_and(|already_existing_name| already_existing_name != name)
            ) {
            key += 1;
            key = key % HASH_BUCKET_COUNT;
        }

        let entry = unsafe { self.inner.get_unchecked(key as usize) };
        entry.update(measurement);
    }
}

impl Debug for HashTable {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.inner.iter().filter(|item| item.name.load(Relaxed) != 0)).finish()
    }
}

// #[derive(Copy, Clone, Debug)]
// #[repr(u16)]
// pub enum BrcTransition {
//     // Can be used as a none transition, maybe need to split them, but it's an optimization for needing less transition types
//     None { next: u8 } = 0,
//     Negate { next: u8 },
//     PushMult { next: u8 },
//     Hash { next: u8 },
//     Complete { next: u8 }
// }
// unsafe impl ZeroedDefault for BrcTransition {}

#[derive(Copy, Clone)]
pub struct BrcTransition {
    next: u8,
    mult_input_by_to_add_current_measurement: u8,
    negate_current_measurement: u8,
    
    // mult_input_by_to_hash: u8,
    // update_table: bool
    combo: u8 // [1 bit / 1 bit]
    
    
    

    // next: u3,

    // 0 1, 10, or 100
    // mult_input_by_to_add_current_measurement: u2,
    
    // 0 or 1
    // negate_current_measurement: u1

    // 0 or 1
    // mult_input_by_to_hash: u1,

    // 0 or 1
    // update_table: u1
    // value: u8
}

impl Debug for BrcTransition {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("BrcTransition")
            .field("next", &self.next())
            .field("mult_input_by_to_add_current_measurement", &self.mult_input_by_to_add_current_measurement())
            .field("negate_current_measurement", &self.negate_current_measurement())
            .field("mult_input_by_to_hash", &self.mult_input_by_to_hash())
            .field("update_table", &self.update_table())
            .finish()
    }
}

unsafe impl ZeroedDefault for BrcTransition {}

impl BrcTransition {
    pub const fn default() -> BrcTransition {
        BrcTransition::new(0, 0, 0, 0, 0)
    }

    pub const fn new(
        next: u8,
        mult_input_by_to_add_current_measurement: u8,
        negate_current_measurement: u8,
        mult_input_by_to_hash: u8,
        update_table: u8
    ) -> BrcTransition {
        debug_assert!(next < 8);
        // debug_assert!(mult_existing_val_by < 2 && mult_existing_val_by > -2);
        debug_assert!(negate_current_measurement < 2);
        debug_assert!(mult_input_by_to_hash < 2);
        debug_assert!(update_table < 2);

        let mut combo = 0;
        combo += mult_input_by_to_hash.deposit_bits(0b0000_0010);
        combo += update_table.deposit_bits(0b0000_0001);

        BrcTransition { next, mult_input_by_to_add_current_measurement, negate_current_measurement, combo }
    }

    #[inline(always)]
    pub fn next(self) -> u8 {
        self.next
    }

    
    #[inline(always)]
    pub fn mult_input_by_to_add_current_measurement(self) -> u8 {
        self.mult_input_by_to_add_current_measurement
    }

    #[inline(always)]
    pub fn negate_current_measurement(self) -> u8 {
        return self.negate_current_measurement
    }

    #[inline(always)]
    pub fn mult_input_by_to_hash(self) -> u8 {
        return self.combo.extract_bits(0b0000_0010)
    }

    #[inline(always)]
    pub fn update_table(self) -> bool {
        return unsafe { core::mem::transmute(self.combo.extract_bits(0b0000_0001)) }
    }
}

#[rustfmt::skip]
pub const STATES: &'static [TransitionTable<u8, BrcTransition>] = &[
    // Search for newline - State 0
    TransitionTable::new(&[
        (b'\n', BrcTransition::new(1, 0, 0, 0, 0))
    ], BrcTransition::new(0, 0, 0, 0, 0)),

    // Single fractional digit - State 1
    TransitionTable::new(&[], BrcTransition::new(2, 1, 0, 0, 0)),
    
    // Decimal point - State 2
    TransitionTable::new(&[], BrcTransition::new(3, 0, 0, 0, 0)),

    // First digit (always present?) - State 3
    TransitionTable::new(&[], BrcTransition::new(4, 10, 0, 0, 0)),

    // Second digit, or negative, or semicolon - State 4
    TransitionTable::new(&[
        (b'-', BrcTransition::new(6, 0, 1, 0, 0)),
        (b';', BrcTransition::new(7, 0, 0, 0, 0))
    ], BrcTransition::new(5, 100, 0, 0, 0)),

    // Possibly the negative after the second digit - State 5
    TransitionTable::new(&[
        (b'-', BrcTransition::new(6, 0, 0, 0, 0)),
        (b';', BrcTransition::new(7, 0, 1, 0, 0))
    ], BrcTransition::default()),

    // The semi after the negative after the second digit >:( - State 6
    TransitionTable::new(&[
        (b';', BrcTransition::new(7, 0, 0, 0, 0))
    ], BrcTransition::default()),

    // Full station name - State 7
    TransitionTable::new(&[
        // Complete
        (b'\n', BrcTransition::new(1, 0, 0, 0, 1))
    ], BrcTransition::new(7, 0, 0, 1, 0)),
];

// pub static BRC: ParseTable<BrcTransition> = ParseTable::new(STATES);
