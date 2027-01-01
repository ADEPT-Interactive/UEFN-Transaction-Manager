# Native Linux preview

Source staged for a Linux maintainer. No Linux execution or compatibility claim. The Windows development host has no installed WSL distribution. The GTK 4 application uses the same Draft model as Windows and the same Rust core as CLI and MCP. It uses GTK controls, native file dialogs and system appearance. There is no web renderer or custom widget ABI. GTK is isolated in this package.

## Dependencies and selection

The only external direct GUI crate is gtk4 0.10.3 with defaults disabled. The system provides GTK 4, GLib/GIO, Pango, Cairo, Graphene, GDK Pixbuf and display backend libraries. Use Rust stable, a C linker, pkg-config and GTK 4 development files. On CachyOS the relevant packages include gtk4 and pkgconf. On Ubuntu the GTK development package is libgtk-4-dev. See [gtk-rs Linux requirements](https://gtk-rs.org/gtk4-rs/stable/latest/book/installation_linux.html). A desktop portal and its compositor-specific backend may be required for sandboxed file selection. Select a new file for export. A provider that pre-creates a file can cause the exclusive writer to refuse it.

The x86_64 Linux Cargo target resolves 78 distinct external package versions across build and runtime dependencies, versus 23 in the Windows GNU desktop graph. See dependencies.json for features, license declarations and the RustSec snapshot. This increased build graph buys native controls, keyboard traversal, input methods, text shaping and platform accessibility. It was preferred provisionally over a second bundled renderer or hand-written FFI. It does not establish startup or installed size. Audit the distribution's system libraries and all notice requirements separately before packaging.

## Editing offline

Open a JSON catalog, managed Verse file or .uefnproject with an existing managed file. Alt+F moves to search. Filter by name or Verse key and use the arrow keys in the offer list. The inspector shows the stable ID and key. Apply or undo pending text before navigation. Tab leaves the description field. Validate opens a selectable report with all catalog issues. Invalid source catalogs need correction before draft operations.

Choose a type and press Create. An alternate belongs to the selected entitlement and a bundle starts with the selected offer. Check the generated defaults and icon reference before using the draft. The All Offers control changes storefront membership. Remove asks for confirmation and retires affected keys in the draft. Undo can restore an applied change. Export requires a new JSON path.

Alt+W opens the read-only Wine path comparison. Enter an absolute prefix, the Linux Content directory and the Windows path reported by the editor. The check uses the shared host adapter with the selected prefix's drive mappings. A prefix can map an entire filesystem. Only use trusted prefixes. No Wine launch, editor attachment, process identification, Workflow handshake, compilation or synchronization occurs.

## Verification on a prepared Linux host

From this directory run **sh check.sh** with rustfmt, coreutils and either a display session or Xvfb with xauth. The script uses two Cargo jobs. It checks GTK availability and formatting, runs core, model and diagnostic tests, builds the GTK executable, and prints executable size and runtime dependencies. The smoke test uses an explicit GDK_BACKEND first, then Xvfb when available, then the active session. No display, timeout or missing completion marker fails the check. Smoke covers filtering, empty results, pending edit protection, price rejection, preview, undo, creation, membership and removal. Diagnostic tests use a temporary synthetic prefix including drive links on Unix. No installation, editor session or release task is invoked.

Use **GDK_BACKEND=wayland target/release/utm-linux --smoke** in a Wayland session and **GDK_BACKEND=x11 target/release/utm-linux --smoke** in X11. Repeat without the flag for manual checks. Check keyboard traversal, Orca labels, 200% scale, file picker cancellation, dark and light system themes, invalid price retention, search, undo and refusal to overwrite existing files. Open ../tests/dynamic.fixture via the file picker's all-files view. Verify six runtime purchase methods and export a fresh JSON copy. Keep editor attachment disabled.

Collect executable and compressed package bytes, unpacked and incremental system dependency sizes, first interactive frame, process RSS and private memory from /proc, and idle and scroll CPU. Separate a clean boot from repeated starts. Record compositor, scaling, display backend and toolkit versions. Run ../bench_linux.py separately for CLI measurements. Wine is unofficial. Use only an authorized test prefix and supported Epic interfaces. A mapped path alone cannot establish connectivity.

## Workflow probe on Linux

The GTK Wine editor dialog separates an offline directory comparison from explicit live actions. Open a descriptor, compare the Linux Content path and reported Windows directory, enter the PID and log and choose Check editor. Compile saved Verse requires a matching check, an unchanged saved file and no unapplied changes. Recheck after each build or change of input. The editor verification runs off the GTK thread. The experimental Linux CLI uses the same probe. Run only with permission on a disposable project and a single editor. Use absolute paths. No real Linux build, Wine editor, save or reconnect has been verified here.

    utm wine-workflow status PROJECT.uefnproject PREFIX PID LOG
    utm wine-workflow compile PROJECT.uefnproject PREFIX PID LOG

The probe requires the same Unix user and network namespace, exactly one mapped project in the editor command line, matching opened-project log under drive_c/users, a stable process birth time and ownership of both the live log and the 127.0.0.1 port 1962 socket inode. It rechecks before sending and after receipt. A Wine server holding the socket instead of the editor, namespace isolation, a relocated log, denied procfs or a missing drive mapping all fail closed. Do not grant broad filesystem or process privileges as a workaround. The process probe never reads the environment. A Workflow response alone cannot authorize asset adoption.

The GTK source adds the opt-in project agent, guarded local sync and recovery, shared restrictions, disclosures and device bindings. Run the native catalog acceptance independently from any Wine checks. Record the exact prefix, drive mappings, Wine build, display backend and editor build with the private acceptance results. Verify wrong-project denial and a new PID after restart before claiming compatibility.

## Private opt-in package

Build the CLI under next and the GUI under next/linux using the locked release profiles. Run sh linux/check.sh from next, then python package_native.py. The script checks the target dependency records, verifies ELF headers, includes notices and validates the tar.xz contents. It has no updater service. For a trusted private build, verify the externally supplied digest and extract each version to a new directory. Launch utm-linux directly. Keep the previous folder and backups for rollback. Never replace a running executable. The package requires system GTK 4 and compatible libraries. The Linux branch has not been executed here.
