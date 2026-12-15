## jiff 1.1.1
### system zone
- try_system(): iana_name = Some("Asia/Bangkok")
- offset now = +07:00
- TZ env = None

### naive local name time to UTC and offset
| zone | case | kind | compatible (UTC) | offset | wall after | earlier (UTC) | later (UTC) |
|---|---|---|---|---|---|---|---|
| Asia/Ho_Chi_Minh | hcm winter name 2025 | Unambiguous { offset: 07:00:00 } | 2025-01-05T15:07:23Z | +07:00 | 2025-01-05 22:07:23 | 2025-01-05T15:07:23Z | 2025-01-05T15:07:23Z |
| Asia/Ho_Chi_Minh | hcm summer name 2025 | Unambiguous { offset: 07:00:00 } | 2025-07-01T05:00:00Z | +07:00 | 2025-07-01 12:00:00 | 2025-07-01T05:00:00Z | 2025-07-01T05:00:00Z |
| Asia/Ho_Chi_Minh | hcm historic 1970-06-01 | Unambiguous { offset: 08:00:00 } | 1970-06-01T04:00:00Z | +08:00 | 1970-06-01 12:00:00 | 1970-06-01T04:00:00Z | 1970-06-01T04:00:00Z |
| Asia/Bangkok | bangkok historic 1970-06-01 | Unambiguous { offset: 07:00:00 } | 1970-06-01T05:00:00Z | +07:00 | 1970-06-01 12:00:00 | 1970-06-01T05:00:00Z | 1970-06-01T05:00:00Z |
| Europe/Berlin | ber winter | Unambiguous { offset: 01:00:00 } | 2025-01-05T21:07:23Z | +01:00 | 2025-01-05 22:07:23 | 2025-01-05T21:07:23Z | 2025-01-05T21:07:23Z |
| Europe/Berlin | ber summer | Unambiguous { offset: 02:00:00 } | 2025-07-01T10:00:00Z | +02:00 | 2025-07-01 12:00:00 | 2025-07-01T10:00:00Z | 2025-07-01T10:00:00Z |
| Europe/Berlin | ber gap 02:00 (first skipped second) | Gap { before: 01:00:00, after: 02:00:00 } | 2025-03-30T01:00:00Z | +02:00 | 2025-03-30 03:00:00 | 2025-03-30T00:00:00Z | 2025-03-30T01:00:00Z |
| Europe/Berlin | ber gap 02:30 | Gap { before: 01:00:00, after: 02:00:00 } | 2025-03-30T01:30:00Z | +02:00 | 2025-03-30 03:30:00 | 2025-03-30T00:30:00Z | 2025-03-30T01:30:00Z |
| Europe/Berlin | ber gap end 03:00 (valid) | Unambiguous { offset: 02:00:00 } | 2025-03-30T01:00:00Z | +02:00 | 2025-03-30 03:00:00 | 2025-03-30T01:00:00Z | 2025-03-30T01:00:00Z |
| Europe/Berlin | ber fold 02:00 (first repeated second) | Fold { before: 02:00:00, after: 01:00:00 } | 2025-10-26T00:00:00Z | +02:00 | 2025-10-26 02:00:00 | 2025-10-26T00:00:00Z | 2025-10-26T01:00:00Z |
| Europe/Berlin | ber fold 02:30 | Fold { before: 02:00:00, after: 01:00:00 } | 2025-10-26T00:30:00Z | +02:00 | 2025-10-26 02:30:00 | 2025-10-26T00:30:00Z | 2025-10-26T01:30:00Z |
| Europe/Berlin | ber fold end 03:00 (valid) | Unambiguous { offset: 01:00:00 } | 2025-10-26T02:00:00Z | +01:00 | 2025-10-26 03:00:00 | 2025-10-26T02:00:00Z | 2025-10-26T02:00:00Z |
| America/New_York | ny winter | Unambiguous { offset: -05:00:00 } | 2025-01-06T03:07:23Z | -05:00 | 2025-01-05 22:07:23 | 2025-01-06T03:07:23Z | 2025-01-06T03:07:23Z |
| America/New_York | ny gap 02:30 | Gap { before: -05:00:00, after: -04:00:00 } | 2025-03-09T07:30:00Z | -04:00 | 2025-03-09 03:30:00 | 2025-03-09T06:30:00Z | 2025-03-09T07:30:00Z |
| America/New_York | ny fold 01:30 | Fold { before: -04:00:00, after: -05:00:00 } | 2025-11-02T05:30:00Z | -04:00 | 2025-11-02 01:30:00 | 2025-11-02T05:30:00Z | 2025-11-02T06:30:00Z |
| Australia/Lord_Howe | lord-howe gap 02:15 (30 min gap) | Gap { before: 10:30:00, after: 11:00:00 } | 2025-10-04T15:45:00Z | +11:00 | 2025-10-05 02:45:00 | 2025-10-04T15:15:00Z | 2025-10-04T15:45:00Z |
| Australia/Lord_Howe | lord-howe fold 01:45 (30 min fold) | Fold { before: 11:00:00, after: 10:30:00 } | 2025-04-05T14:45:00Z | +11:00 | 2025-04-06 01:45:00 | 2025-04-05T14:45:00Z | 2025-04-05T15:15:00Z |

### epoch to local
| zone | epoch | local | offset |
|---|---|---|---|
| Asia/Ho_Chi_Minh | 1736114843 | 2025-01-06 05:07:23 | +07:00 |
| Asia/Tokyo | 1736114843 | 2025-01-06 07:07:23 | +09:00 |
| Europe/Berlin | 1736114843 | 2025-01-05 23:07:23 | +01:00 |
| America/New_York | 1736114843 | 2025-01-05 17:07:23 | -05:00 |
| Europe/Berlin | 1761438600 | 2025-10-26 02:30:00 | +02:00 |
| Europe/Berlin | 1761442200 | 2025-10-26 02:30:00 | +01:00 |
| America/New_York | 1762061400 | 2025-11-02 01:30:00 | -04:00 |
| America/New_York | 1762065000 | 2025-11-02 01:30:00 | -05:00 |
| Asia/Ho_Chi_Minh | 1000000000 | 2001-09-09 08:46:40 | +07:00 |

- throughput: 1000000 naive-to-UTC conversions (Europe/Berlin) in 42.1 ms = 42 ns each (acc 1751279093202000)
