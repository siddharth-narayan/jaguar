#![feature(allocator_ext)]
use std::fmt::Debug;
use parse::brc::{HASH_BUCKET_COUNT_LARGE, HASH_BUCKET_COUNT_SMALL};
use std::{alloc::{Global, System}, collections::HashSet, ffi::c_void, fs::File, io::Read, mem, ptr::null_mut, sync::{Arc, Mutex, mpsc}, thread::{self, sleep}, time::{Duration, SystemTime}};
use hip::{Dim, Error, device::Device, hip_device_sync, hip_init, launch::Module, mem::{HIPAllocator, HIPManagedAllocator}};
use parse::{brc::{BrcTransition, HashTable, STATES}, table::ParseTable};
use x86::brc;

static KERNEL: &[u8] = include_bytes!("jaguar_amdgpu.elf");

pub fn main() {
    let mut text = Vec::new();
    text.push('\n' as u8); // IMPORTANT! Without this, the first processor will continue backwards beyond the buffer

    let mut file = File::open("example-10.txt").unwrap();
    // let mut file = File::open("example-100K.txt").unwrap();
    file.read_to_end(&mut text).expect("Failed to read file");
    
    // println!("text: {}, len: {}", String::from_utf8(text.clone()).unwrap(), String::from_utf8(text.clone()).unwrap().len() );
    let name_table = NameTable::new(collect_names(&text[1..]));
    println!("{:#?}", name_table);

    let tree = name_table.build_tree();
    println!("tree: {:#?}", tree);

    // println!("Finished reading file");
    // let parse_table = Box::new(ParseTable::new(STATES));

    // // cpu(&text, &parse_table, 16, 128);

    // // if let Err(e) = gpu(&text, &parse_table, Dim { x: 64, y: 1, z: 1 }, Dim { x: 1024, y: 1, z: 1 }) {
    // if let Err(e) = gpu(&text, &parse_table, Dim { x: 1, y: 1, z: 1 }, Dim { x: 1, y: 1, z: 1 }) {
    //     println!("GPU error: [{}] {}", e.name(), e.description());
    // }

    // text.leak();
}

#[derive(Debug, Clone)]
pub struct NameTable<'a>(Vec<(usize, &'a str)>);
impl<'a> NameTable<'a> {
    pub fn new<Collection: IntoIterator<Item = &'a str>>(nameset: Collection) -> NameTable<'a> {
        let mut vec = nameset.into_iter().enumerate().collect::<Vec<_,>>();
        vec.sort_by(|item, item_next| item.1.cmp(item_next.1));

        NameTable(vec)
    }

    pub fn build_tree(&self) -> Node {
        let names = &self.0;
        build_tree_ex(names, 0)
    }
}

impl Debug for TwoCharTree {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let tree = (self.tree.iter().enumerate().filter_map(|(index, item)| {
            
        match item.as_ref() {
            Some(i) => Some((String::from_utf8(index.to_be_bytes()[6..8].to_vec()).unwrap(), i)),
            None => None
        }
    })).collect::<Vec<_>>();
        f.debug_list()
            .entries(
                tree
            )
            .finish()
    }
}

fn build_tree_ex(names: &[(usize, &str)], depth: usize) -> Node {
    if names.len() == 1 {
        return Node::Name(names.get(0).unwrap().0)
    }

    let name_compare_index = depth * 2;

    let mut tree = TwoCharTree::new();
    let names_sections = names.chunk_by(|first_name, second_name| {
        first_name.1.get(name_compare_index..name_compare_index + 2).cmp(&second_name.1.get(name_compare_index..name_compare_index + 2)).is_eq()
    });
    
    println!("chunks: {:#?}", names_sections);
    for section in names_sections {
        // println!("name_compare_index {}", name_compare_index);
        let first_char = section[0].1.as_bytes().get(name_compare_index).unwrap_or(&0);
        let second_char = section[0].1.as_bytes().get(name_compare_index + 1).unwrap_or(&0);
        tree.insert(TwoCharTree::index(*first_char, *second_char), build_tree_ex(section, depth + 1));
    }
    
    Node::Tree(tree)
}

#[derive(Clone, Debug)]
pub enum Node {
    Name(usize),
    Tree(TwoCharTree)
}

#[derive(Clone)]
struct TwoCharTree {
    tree: Box<[Option<Node>; u16::MAX as usize]>
}

impl TwoCharTree {
    pub fn new() -> TwoCharTree {
        let tree: Box<core::mem::MaybeUninit<[Option<Node>; 65535]>>= Box::new_uninit();
        let mut tree: Box<[Option<Node>; 65535]> = unsafe { tree.assume_init() };
        for item in tree.iter_mut() {
            *item = None;
        };

        TwoCharTree { tree }
    }

    fn index(first_char: u8, second_char: u8) -> usize {
        ((first_char as usize) << u8::BITS) + second_char as usize
    }

    pub fn next(&self, index: usize) -> Option<&Node> {
        self.tree.get(index).unwrap().as_ref()
    }

    pub fn insert(&mut self, index: usize, node: Node) {
        let slot = self.tree.get_mut(index).unwrap();
        *slot = Some(node)
    }
}


pub fn collect_names(text: &[u8]) -> HashSet<&str> {
    let mut set = HashSet::new();

    let mut names_collected = 0;
    let mut start_index = 0;

    // while names_collected < 1_000_000 {
    while names_collected < 4 {
        println!("names: {}", names_collected);
        let semi_index = next_semi(text, start_index).unwrap();

        println!("inserting indices {}..{}", start_index, semi_index);
        set.insert(str::from_utf8(&text[start_index..semi_index]).unwrap());

        start_index = next_newline(text, start_index).unwrap() + 1;
        println!("start: {}", start_index);
        names_collected += 1;
    }

    set
}

#[inline(always)]
fn next_semi(text: &[u8], from: usize) -> Option<usize> {
    for (index, char) in text[from..].iter().enumerate() {
        if *char == b';' {
            return Some(index + from) // '+ from' to account for iter enumeration offset
        }
    }

    None
}

#[inline(always)]
fn next_newline(text: &[u8], from: usize) -> Option<usize> {
    for (index, char) in text[from..].iter().enumerate() {
        if *char == b'\n' {
            return Some(index + from)
        }
    }

    None
}

fn gpu(text: &[u8], parse_table: &ParseTable<BrcTransition>, dim: Dim, block_dim: Dim) -> Result<(), Error> {
    let time = SystemTime::now();
    hip_init(0)?;
    let module = Module::load(KERNEL)?;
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