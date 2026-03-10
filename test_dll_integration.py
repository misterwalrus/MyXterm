import ctypes, time

lib = ctypes.CDLL("/home/andres/MyXterm/terminal-stack/target/release/libterminal_ffi.so")

lib.terminal_create.argtypes = [ctypes.c_size_t, ctypes.c_size_t]
lib.terminal_create.restype = ctypes.c_void_p

lib.terminal_open_ssh.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_uint16, ctypes.c_bool, ctypes.c_char_p]
lib.terminal_open_ssh.restype = ctypes.c_int

lib.terminal_poll_output.argtypes = [ctypes.c_void_p, ctypes.c_size_t]
lib.terminal_poll_output.restype = ctypes.c_int

lib.terminal_get_screen.argtypes = [ctypes.c_void_p]
lib.terminal_get_screen.restype = ctypes.c_void_p

lib.terminal_string_free.argtypes = [ctypes.c_void_p]
lib.terminal_string_free.restype = None

lib.terminal_close.argtypes = [ctypes.c_void_p]
lib.terminal_close.restype = ctypes.c_int

lib.terminal_destroy.argtypes = [ctypes.c_void_p]
lib.terminal_destroy.restype = None

h = lib.terminal_create(120, 30)
assert h

# Use key auth (identity path), or password_auth=True if needed
rc = lib.terminal_open_ssh(h, b"andres@localhost", 22, False, b"/home/andres/.ssh/id_ed25519")
print("open rc:", rc)

for _ in range(30):
    rc = lib.terminal_poll_output(h, 8192)
    if rc < 0:
        break
    if rc == 0:
        break
    time.sleep(0.05)

p = lib.terminal_get_screen(h)
if p:
    s = ctypes.cast(p, ctypes.c_char_p).value.decode("utf-8", "replace")
    print("SCREEN:\\n", s[:800])
    lib.terminal_string_free(p)

print("close rc:", lib.terminal_close(h))
lib.terminal_destroy(h)

