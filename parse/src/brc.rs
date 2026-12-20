
use core::{alloc::Allocator, sync::atomic::{Atomic, Ordering::{Relaxed, SeqCst}}};
use core::hint::unlikely;

use alloc::{boxed::Box, format, vec::Vec};
use alloc::fmt::Debug;
use crate::table::{FAIL, ParseTable, TransitionTable, UNCALL, ZeroedDefault};

pub const HASH_BUCKET_COUNT_LARGE: usize = 2usize.pow(19);
pub const HASH_BUCKET_COUNT_SMALL: usize = 65536 / size_of::<HashEntry>();

struct NameTable<'a>(pub Vec<&'a [u8]>);

enum Node {
    Name(usize),
    Tree(TwoCharTree)
}

struct TwoCharTree {
    tree: [Option<Box<Node>>; u16::MAX as usize]
}

impl TwoCharTree {
    pub fn next(&self, first_char: u8, second_char: u8) -> Option<&Box<Node>> {
        let index = ((first_char as usize) << u8::BITS) + second_char as usize;
        self.tree.get(index).unwrap().as_ref()
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HashEntry {
    // taken: Atomic<bool>,
    name: u64,
    min: i16,
    max: i16,
    total: i32,
    station_count: u32
}

impl HashEntry {
    #[inline(always)]
    pub fn update(&mut self, measurement: i16) {
        self.min = self.min.min(measurement);
        self.max = self.max.max(measurement);
        self.total += measurement as i32;
        self.station_count += 1;
    }

    pub fn merge(&mut self, other: HashEntry) {
        self.name = other.name;
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
        self.station_count += other.station_count;
        self.total += other.total;
    }
}

impl Debug for HashEntry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let bytes = self.name.to_le_bytes();
        // let str =  str::from_utf8(&bytes).unwrap();

        f.debug_struct("HashEntry")
            .field("name", &format_args!("{:?} ({})", bytes, str::from_utf8(&bytes).unwrap_or("Weird didnt work bruh")))
            .field("min", &self.min)
            .field("max", &self.max)
            .field("total", &self.total)
            .field("station_count", &self.station_count)
            .finish()
    }
}
#[repr(C)]
pub struct HashTable<const T: usize> {
    inner: [HashEntry; T]
}

impl<const T: usize> HashTable<T> {
    pub fn new_in<A: Allocator>(allocator: A) -> Box<HashTable<T>, A> {
        // Safe because zeroed HashTable is valid
        let mut table = unsafe { Box::<HashTable<T>, A>::new_zeroed_in(allocator).assume_init() };
        for entry in &mut table.inner {
            entry.name = 0;
            entry.min = 999i16.into();
            entry.max = (-999i16).into();
        }

        table
    }

    #[inline(always)]
    pub fn update(&mut self, name: u64, measurement: i16) {
        let mut key = name as usize % T;
        let mut inc_count = 0;
        while let entry = unsafe { self.inner.get_unchecked(key) } 
            && (entry.name != 0 && entry.name != name) {
            key += 1;
            key = key % T;
            inc_count += 1;

            if inc_count > T / 10 {
                return;
                // panic!("No slots left in HashTable");
            }
        }

        let entry = unsafe { self.inner.get_unchecked_mut(key as usize) };
        entry.name = name;
        entry.update(measurement);

        // println!("yay");
    }

    pub fn insert(&mut self, new_entry: HashEntry) {
        let mut key = new_entry.name as usize % T;

        while let entry = unsafe { self.inner.get_unchecked(key) } 
            && (entry.name != 0 && entry.name != new_entry.name) {
            key += 1;
            key = key % T;
        }

        let entry = unsafe { self.inner.get_unchecked_mut(key as usize) };
        entry.name = new_entry.name;
        entry.merge(new_entry);
    }

    pub fn extend<const X: usize>(&mut self, other: &HashTable<X>) {
        for entry in &other.inner {
            if unlikely(entry.name != 0) {
                self.insert(*entry);
            }
        }
    }
}

impl<const T: usize> Debug for HashTable<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self.inner.iter().filter(|item| item.name != 0)).finish()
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
        (b'-', BrcTransition::new(6, 0, 1, 0, 0)),
        (b';', BrcTransition::new(7, 0, 0, 0, 0))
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
