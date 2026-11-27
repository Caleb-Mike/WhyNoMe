# Local compatibility patch

Source: crates.io `xattr` 0.2.3, pulled transitively through GPUI 0.2.2 → gpui_http_client → zed-async-tar.

The only source change is in `src/sys/mod.rs`: on Linux/Android, use `libc::ENODATA` for a missing extended attribute rather than the removed `libc::ENOATTR` alias. Other platforms retain the original constant. Both upstream licenses are included.

This avoids downgrading unrelated Wayland/process dependencies just to restore an obsolete alias. Remove this patch when GPUI's tar dependency accepts a maintained xattr version.
