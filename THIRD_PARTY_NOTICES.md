# Third-party notices

Retime's own code is released under the MIT License (see `LICENSE`). Retime uses and bundles the third-party components below.

## Slint

Retime's user interface is built with Slint (https://slint.dev), used under the Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0. As the license requires, Retime shows attribution to Slint in its About dialog and states "Made with Slint" in the README. The license text is available at https://slint.dev/terms-and-conditions.

## ExifTool

Retime bundles ExifTool 13.68 by Phil Harvey (https://exiftool.org), unmodified, as a separate executable in the `exiftool/` folder. Retime starts it as an external process and does not link to it. ExifTool is free software distributed under the same terms as Perl itself: you can redistribute it and/or modify it under the terms of either the Perl Artistic License or the GNU General Public License. The ExifTool source and license files are available at https://exiftool.org and are included in the bundled folder.

## Rust crates

Planned dependencies. This list is checked against the real dependency tree before every release.

| Crate | Purpose | License |
|---|---|---|
| slint | GUI toolkit | see the Slint section above |
| lofty | Audio tag reading and writing | MIT or Apache-2.0 |
| nom-exif | EXIF and media track reading | MIT |
| chrono or jiff (one of them) | Dates, time zones, offsets | chrono: MIT or Apache-2.0; jiff: MIT or Unlicense |
| rfd | Native folder dialog | MIT |
| regex | Pattern matching | MIT or Apache-2.0 |
| walkdir | Folder walking | MIT or Unlicense |
| clap | Command-line parsing | MIT or Apache-2.0 |
| serde, serde_json | Settings and journal files | MIT or Apache-2.0 |
| tracing, tracing-subscriber | Logging | MIT |
| windows-sys | Windows API bindings | MIT or Apache-2.0 |
| filetime (only if used) | File time setting, if `std::fs::FileTimes` is not enough | MIT or Apache-2.0 |
