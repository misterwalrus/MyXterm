# Python UI M10 Scaffold

This is the M10 scaffold for the direct FFI path:

`Python UI -> C ABI (direct FFI) -> terminal-core`

## What is implemented

- Left region: remote browser with manual refresh button (no auto-refresh)
- Right-top: interactive terminal area
- Pre-connection welcome page with quick how-to
- Profile management menu (create/edit/delete/select)
- Right-bottom: transfer area split into two side-by-side panes
- Direct FFI wiring for connect/disconnect, input send, and redraw polling

## Run

From repo root:

```bash
python3 python-ui-m10/app.py
```

If your shared library is not in the default path, set:

```bash
export TERMINAL_FFI_LIB=/absolute/path/to/libterminal_ffi.so
```

Then run again.

## Notes

- Profiles are stored at:
  `~/.config/myxterm/profiles.json`
- The remote browser panel in this milestone is scaffold-level (manual refresh behavior and region layout are in place).
