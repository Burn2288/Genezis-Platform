"""Synthetic capability check; no adapter fallback or host changes."""
import ctypes
import errno
import json
import os
import platform
import stat
import tempfile

assert platform.system() == "Linux" and platform.machine() == "x86_64"
libc = ctypes.CDLL(None, use_errno=True)


class How(ctypes.Structure):
    _fields_ = [("flags", ctypes.c_ulonglong), ("mode", ctypes.c_ulonglong),
                ("resolve", ctypes.c_ulonglong)]


def select(root, path):
    how = How(os.O_PATH | os.O_CLOEXEC, 0, 15)
    fd = libc.syscall(437, root, path, ctypes.byref(how), ctypes.sizeof(how))
    return fd, ctypes.get_errno() if fd < 0 else 0


checks = {}
with tempfile.TemporaryDirectory(prefix="dev04-capability-") as root:
    with open(root + "/file", "wb") as output:
        output.write(b"synthetic pinned regular bytes")
    r = os.open(root, os.O_PATH | os.O_DIRECTORY)
    f, error = select(r, b"file")
    assert f >= 0, error
    data = os.open("/proc/self/fd/" + str(f), os.O_RDONLY | os.O_CLOEXEC)
    assert os.read(data, 100) == b"synthetic pinned regular bytes"
    a, b = os.fstat(f), os.fstat(data)
    assert (a.st_dev, a.st_ino, a.st_mode) == (b.st_dev, b.st_ino, b.st_mode)
    checks["regular_bytes_and_pinned_identity"] = True
    proc = os.open("/proc/self/fd", os.O_PATH | os.O_DIRECTORY)
    buffer = ctypes.create_string_buffer(256)
    assert libc.fstatfs(proc, buffer) == 0
    magic = ctypes.c_long.from_buffer(buffer).value
    assert magic == 0x9FA0
    checks["trusted_kernel_procfs_magic"] = hex(magic)
    os.symlink("file", root + "/link")
    failed, error = select(r, b"link")
    assert failed == -1 and error == errno.ELOOP
    checks["symlink_rejected_errno"] = error
    failed, error = select(r, b"../")
    assert failed == -1 and error == errno.EXDEV
    checks["beneath_escape_rejected_errno"] = error
    os.mkfifo(root + "/fifo")
    fifo, error = select(r, b"fifo")
    assert fifo >= 0 and stat.S_ISFIFO(os.fstat(fifo).st_mode)
    checks["fifo_selected_with_opath_without_data_open"] = True
    slash = os.open("/", os.O_PATH | os.O_DIRECTORY)
    failed, error = select(slash, b"proc")
    assert failed == -1 and error == errno.EXDEV
    checks["existing_mount_boundary_rejected_errno"] = error
    for fd in (slash, fifo, proc, data, f, r):
        os.close(fd)
print(json.dumps({"kernel": platform.release(), "machine": platform.machine(),
                  "resolve_flags": 15, "checks": checks,
                  "limits": "Kernel capability, not adapter acceptance. No mount namespace created."}, sort_keys=True))
