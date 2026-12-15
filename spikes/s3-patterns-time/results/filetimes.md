
### 1. set created, modified, accessed with nanosecond inputs; read back
| step | created | modified | accessed |
|---|---|---|---|
| requested created / modified / accessed | 2025-01-05 22:07:23.123456700 | 2025-01-05 22:07:24.987654300 | 2025-01-06 00:00:00.500000000 |
| read back | 2025-01-05 22:07:23.123456700 | 2025-01-05 22:07:24.987654300 | 2025-01-06 00:00:00.500000000 |

difference read back minus requested (ns): created 0, modified 0, accessed 0 (NTFS ticks are 100 ns)
whole-second inputs: created exact = true, modified exact = true, accessed exact = true

### 2. date range (modified time, other two set to the same value)
| step | created | modified | accessed |
|---|---|---|---|
| 1970-01-01 00:00:00: set ok | 1970-01-01 00:00:00.000000000 | 1970-01-01 00:00:00.000000000 | 1970-01-01 00:00:00.000000000 |
| 1969-12-31 23:59:59: set ok | 1969-12-31 23:59:59.000000000 | 1969-12-31 23:59:59.000000000 | 1969-12-31 23:59:59.000000000 |
| 1904-01-01 00:00:00 (QuickTime epoch): set ok | 1904-01-01 00:00:00.000000000 | 1904-01-01 00:00:00.000000000 | 1904-01-01 00:00:00.000000000 |
| 1601-01-01 00:00:01: set ok | 1601-01-01 00:00:01.000000000 | 1601-01-01 00:00:01.000000000 | 1601-01-01 00:00:01.000000000 |
| 1601-01-01 00:00:00 (FILETIME 0): set failed | cannot set file timestamp to 0 | | |
| 2106-02-07 06:28:16 (u32 limit + 1): set ok | 2106-02-07 06:28:16.000000000 | 2106-02-07 06:28:16.000000000 | 2106-02-07 06:28:16.000000000 |
| 3000-01-01 00:00:00: set ok | 3000-01-01 00:00:00.000000000 | 3000-01-01 00:00:00.000000000 | 3000-01-01 00:00:00.000000000 |

### 3. read-only file
| step | created | modified | accessed |
|---|---|---|---|
| open with write access: failed | Access is denied. (os error 5) (code Some(5)) | | |
| open with FILE_WRITE_ATTRIBUTES only: ok | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |

read-only attribute still set afterwards: true
append write to read-only file: failed: Access is denied. (os error 5)

### 4. Vietnamese file names (NFC and NFD forms)
| step | created | modified | accessed |
|---|---|---|---|
| `NFC name` (31 UTF-16 units), listed by read_dir = true | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| `NFD name` (42 UTF-16 units), listed by read_dir = true | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |

### 5. path longer than 260 characters
| step | created | modified | accessed |
|---|---|---|---|
| plain path length | 407 chars | | |
| create via plain path | ok | | |
| set_times + read via plain path: ok | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| set_times + read via \\?\ path: ok | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| read_dir of long directory lists the file | 1 | | |
| Path::exists on plain long path | true | | |
| relative display | 329 | | |

### 6. does a later write reset the times?
| step | created | modified | accessed |
|---|---|---|---|
| after set_times | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| (a) in-place append through another handle | 2025-01-05 22:07:23.000000000 | 2026-12-15 12:56:19.526214500 | 2026-12-15 12:56:19.526214500 |
| (b) write on the same handle AFTER set_times, then close | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| (c) write then set_times on the same handle, then close | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| (d) read-only attribute set then cleared | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| (e) after reading the whole file | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2026-12-15 12:56:19.529814700 |
| (f) std::fs::rename(temp, original) | 2026-12-15 12:56:19.529814700 | 2026-12-15 12:56:19.531319200 | 2026-12-15 12:56:19.531319200 |
| (g) before ReplaceFileW (original with set times) | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |
| (g) replacement file as created | 2026-12-15 12:56:19.531565300 | 2026-12-15 12:56:19.531565300 | 2026-12-15 12:56:19.531565300 |
| (g) after ReplaceFileW | 2025-01-05 22:07:23.000000000 | 2026-12-15 12:56:19.531565300 | 2026-12-15 12:56:19.531565300 |
| (g) set_times after ReplaceFileW | 2025-01-05 22:07:23.000000000 | 2025-01-05 22:07:24.000000000 | 2025-01-06 00:00:00.000000000 |

(h) restore after write: modified moved by write = true, restored exactly = true

### 8. hidden and system files (RTM-Q4)
| file (first characters) | attributes | listed by read_dir | set_times ok | FILE_WRITE_ATTRIBUTES ok |
|---|---|---|---|---|
| `IMG_20250105_220723.jpg` | 0x20 () | true | yes | yes |
| `hidden_IMG_20250105_220723.jpg` | 0x2 (HIDDEN ) | true | yes | yes |
| `system_IMG_20250105_220723.jpg` | 0x4 (SYSTEM ) | true | yes | yes |
| `hidden_system_IMG_20250105_220723.jpg` | 0x6 (HIDDEN SYSTEM ) | true | yes | yes |
| `hidden_readonly_IMG_20250105_220723.jpg` | 0x3 (HIDDEN READONLY) | true | no (5) | yes |
| `._IMG_20250105_220723.jpg` | 0x20 () | true | yes | yes |
| `.trashed-1736114843-IMG_20250105_220723.jpg` | 0x20 () | true | yes | yes |

enumerating `<volume>\System Volume Information`: error Access is denied. (os error 5) (code Some(5))

set_times cost: 2000 files in 787.4 ms = 393.7 us per file (open + set_times + close)
