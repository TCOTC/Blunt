import ctypes as ct
import os
import time
from ctypes import wintypes as wt

KERNEL = ct.WinDLL("kernel32", use_last_error=True)
PSAPI = ct.WinDLL("psapi", use_last_error=True)
KERNEL.GetCurrentProcess.restype = wt.HANDLE
KERNEL.OpenProcess.restype = wt.HANDLE


def check(result):
    if not result:
        raise ct.WinError(ct.get_last_error())


def isolate(core: int):
    handle = wt.HANDLE(KERNEL.GetCurrentProcess())
    check(KERNEL.SetPriorityClass(handle, 0x4000))
    check(KERNEL.SetProcessAffinityMask(handle, ct.c_size_t(1 << core)))
    os.environ["GOMAXPROCS"] = "1"


def counter():
    idle, kernel, user = (ct.c_uint64() for _ in range(3))
    check(KERNEL.GetSystemTimes(ct.byref(idle), ct.byref(kernel), ct.byref(user)))
    return idle.value, kernel.value + user.value


def busy(first, last):
    elapsed = last[1] - first[1]
    if elapsed <= 0:
        raise RuntimeError("CPU sample too short")
    return round(100 * (1 - (last[0] - first[0]) / elapsed), 2)


def load(seconds):
    first = counter()
    time.sleep(seconds)
    return busy(first, counter())


def process_clock(pid):
    handle = wt.HANDLE(KERNEL.OpenProcess(0x1000, False, pid))
    check(handle)
    try:
        created, exited, kernel, user = (ct.c_uint64() for _ in range(4))
        check(KERNEL.GetProcessTimes(handle, ct.byref(created), ct.byref(exited),
                                     ct.byref(kernel), ct.byref(user)))
        return time.perf_counter_ns(), (kernel.value + user.value) * 100
    finally:
        check(KERNEL.CloseHandle(handle))


class Memory(ct.Structure):
    _fields_ = [("cb", wt.DWORD), ("PageFaultCount", wt.DWORD)] + [
        (name, ct.c_size_t) for name in (
            "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
            "PagefileUsage", "PeakPagefileUsage", "PrivateUsage",
        )
    ]


def process_memory(pid):
    handle = wt.HANDLE(KERNEL.OpenProcess(0x0410, False, pid))
    check(handle)
    try:
        info = Memory()
        info.cb = ct.sizeof(info)
        check(PSAPI.GetProcessMemoryInfo(handle, ct.byref(info), info.cb))
        return {
            "working_set": info.WorkingSetSize,
            "peak_working_set": info.PeakWorkingSetSize,
            "private_bytes": info.PrivateUsage,
        }
    finally:
        check(KERNEL.CloseHandle(handle))
