# Verify a native rebuild

This check compares private UTM 5 artifacts built independently from one authenticated source ZIP. It does not execute any installer, launch an editor or modify a user profile. Run only local builds you trust. Compare on the same operating system and toolchain. A different compiler, system SDK, GTK build, Rust copyright file, NSIS tool, Python or compression library can produce different bytes.

## Prepare two inputs

1. Match the source archive SHA-256 against a trusted copy of its digest. Extract twice under separate, empty parent paths with different lengths. Use a path with spaces for one copy. Check every line of `SHA256SUMS` at each root, including the four Cargo lockfiles. Keep both target directories independent.
2. Follow the prerequisites for [Windows](WINDOWS-BUILD.md) or [Linux](LINUX-RUN.md). Keep the ordinary Cargo cache. Use the same native target and compiler for both builds. Record `rustc -vV`, `cargo -V`, the SDK and packaging tool versions. On Windows keep the reviewed WebView2 loader and NSIS compiler pins. On Linux use the same distribution libraries.
3. Use fresh shells without custom Rust flags, compiler wrappers, alternate targets or redirected Cargo output. The release driver keeps one job and uses the locked, offline profile. Run the two builds in sequence.

## Windows

In each extracted `next` directory run these commands. Supply the absolute path of the previously reviewed NSIS compiler as `$MakeNsis`. The last command creates a private, unregistered test installer. It does not run that installer.

```powershell
pwsh -NoProfile -File tests/windows_release.ps1 -Phase Build
if ($LASTEXITCODE) { throw 'Native build failed' }
python studio/windows/package.py $MakeNsis
if ($LASTEXITCODE) { throw 'Private setup assembly failed' }
```

From the first `next` directory set `$Second` to the second copy's `next` folder. Run the comparison once.

```powershell
python tests/compare_builds.py target (Join-Path $Second 'target') --delivery
if ($LASTEXITCODE) { throw 'Investigate differing artifacts' }
```

## Linux

Run `sh tests/linux_release.sh build` in each extracted `next` directory as a normal user. This creates the native tarball and desktop archive. For the build comparison only, the X11 and Wayland phases need not be repeated. From the first `next` directory, with `SECOND` set to the second copy's `next` folder, run the comparison.

```sh
python3 tests/compare_builds.py target "$SECOND/target" --delivery
```

## Interpreting the result

[The release driver](release_build.py) remaps diagnostic paths under the build tree, Cargo cache and user home at compile time. GNU Windows links with a zero COFF timestamp. MSVC uses its reproducible link mode. The assembly step also checks the executable bytes before packing. The private NSIS input timestamps are fixed on temporary copies. The original executable and signed system loader are never patched.

Cargo 1.101 used different crate identities for an external local dependency under two absolute directory names on Windows GNU. A small test with an identical path dependency and `TypeId` reproduced this even when source locations had been remapped. Studio now builds in an ephemeral workspace above its three source directories. Only Studio is a member. The command copies the original Studio lockfile and lifts its profile tables to the workspace root, preserves the relative paths of the core and shared desktop code and compares the resolved production dependencies and enabled features with the original graph. Cargo writes to the usual `studio/target`. The temporary sources are discarded after compilation. The other three lockfiles and the usual development build remain independent.

The GNU linker sorts Windows import records by the input archive filename. Moving the output to a different drive could change the order of Rust system archives and application archives. The release driver now copies the compiler’s own import archives to a temporary subdirectory of the component target folder. It adds that path only for the final link. The source archives, Cargo output and toolchain remain independent, and those import archives never ship. To exercise this case, put one source tree on the compiler’s drive and the second on a separate local drive. Inspect the component hashes before attributing a difference to the ZIP or setup compressor.

The two native commands each record the executable name, binary digest, compiler identity and a common source digest alongside their own output. The packager recomputes the source digest and checks the bytes it is about to ship against both records. The input set includes the production manifests and locks, embedded examples and guides, Studio renderer, assets and release driver. These records are local checks against accidental mixing or interruption. They do not provide publisher authentication. The broader source pin also covers documentation, tests and distribution tooling.

[The comparator](tests/compare_builds.py) checks distinct output files, archive hashes, the extracted program and notice inventory, and the manifest. It then compares the actual bytes. Omitting `--delivery` limits the result to native archives. Preserve the JSON beside the source digest. Recheck both input manifests after building. This is a check of those inputs and outputs only. It cannot establish publisher identity or prove functional compatibility. Registration, the retained 4.x distribution and a signed release are separate checks.
