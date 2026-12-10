#!/usr/bin/env bash
set -euo pipefail

cd ./amdgpu
cargo build --profile release
cp -f ../target/amdgcn-amd-amdhsa/release/jaguar_amdgpu.elf ../jaguar/src

cd ../jaguar
cargo build --profile release
llvm-objdump --disassemble-all src/jaguar_amdgpu.elf > kernel-disassembly
llvm-objdump -Cdl --disassemble-all ../target/release/jaguar > jaguar-disassembly

# Either
# rocprofv3 --att --att-buffer-size 0x80000000 -d trace -- ../target/release/jaguar > out
# Or
../target/release/jaguar > out

# rocprof-compute-viewer