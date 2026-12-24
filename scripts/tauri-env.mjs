import { existsSync, readdirSync } from 'node:fs';
import { delimiter, join } from 'node:path';

/**
 * Resolves the Rust build environment for Tauri.
 *
 * On machines without Visual Studio Build Tools we cross-compile with the
 * portable `cargo-xwin` + `llvm-mingw` toolchain from
 * `%LOCALAPPDATA%\aura-toolchain` targeting `x86_64-pc-windows-msvc`. When that
 * toolchain is not installed (or `AURA_TAURI_NATIVE=1` is set), Tauri uses the
 * default native Rust toolchain instead.
 */
export function resolveTauriToolchain(baseEnv = process.env) {
  const result = { cross: false, env: { ...baseEnv }, extraArgs: [] };
  if (baseEnv.AURA_TAURI_NATIVE === '1') return result;

  const local = baseEnv.LOCALAPPDATA;
  if (!local) return result;

  const toolchain = join(local, 'aura-toolchain');
  const xwinBin = join(toolchain, 'cargo-xwin');
  const cache = join(toolchain, 'xwin-cache-clang');
  const llvmParent = join(toolchain, 'llvm-mingw');
  if (
    !existsSync(join(xwinBin, 'cargo-xwin.exe')) ||
    !existsSync(cache) ||
    !existsSync(llvmParent)
  ) {
    return result;
  }

  // The archive unpacks either directly into llvm-mingw/ or into a versioned subfolder.
  let llvmDir = llvmParent;
  if (!existsSync(join(llvmDir, 'bin', 'llvm-rc.exe'))) {
    const child = readdirSync(llvmParent, { withFileTypes: true }).find(
      (entry) => entry.isDirectory() && existsSync(join(llvmParent, entry.name, 'bin', 'llvm-rc.exe')),
    );
    if (!child) return result;
    llvmDir = join(llvmParent, child.name);
  }

  const sysroot = join(cache, 'windows-msvc-sysroot', 'windows-msvc-sysroot');
  const libDir = join(sysroot, 'lib', 'x86_64-unknown-windows-msvc');
  const includeDir = join(sysroot, 'include');
  if (!existsSync(libDir) || !existsSync(includeDir)) return result;

  const env = { ...baseEnv };
  const pathKey = Object.keys(env).find((key) => key.toLowerCase() === 'path') ?? 'PATH';
  const cargoBin = join(env.USERPROFILE ?? '', '.cargo', 'bin');
  env[pathKey] = [join(llvmDir, 'bin'), xwinBin, cargoBin, env[pathKey] ?? '']
    .filter(Boolean)
    .join(delimiter);
  env.XWIN_CROSS_COMPILER = 'clang';
  env.XWIN_CACHE_DIR = cache;
  env.LIB = libDir;
  env.INCLUDE = includeDir;
  // tauri-build compiles the Windows resource with the MSVC `rc.exe` interface;
  // llvm-rc accepts the same flags and ships with llvm-mingw.
  env.RC = join(llvmDir, 'bin', 'llvm-rc.exe');

  return {
    cross: true,
    env,
    extraArgs: ['--runner', 'cargo-xwin', '--target', 'x86_64-pc-windows-msvc'],
  };
}
