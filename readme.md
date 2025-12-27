# log-merger

`log-merger` is a Rust-based command-line application that can be used to merge multiple differing log files together in to a single coherent log file.

## Overview

The general idea of this application is that it can be used to merge multiple chat log files that, while having the same name, may have been produced on different devices at different points in time (each with their own contents) in to a single coherent file; that is, to say, as if it they were originally all in a single file to begin with. It will then take in to consideration the date/time stamp associated with each capture, in order to preserve the correct chronologicity. This inadvertently means that each unique line within a log file requires a date/time stamp in order to identify it.

Given that, in one directory, you have a file named `chat.log` with the following contents:

```log
[2025/03/04 14:55:55] Some body once told me
[2025/05/06 16:55:55] I ain't the sharpest tool in the shed
```

Given that, in another directory, you also have a file named `chat.log` with the following contents:

```log
[2025/04/05 15:55:55] The world was gonna roll me
```

Using this application, providing both input directories along with a date/time format of `[%Y/%m/%d %H:%M:%S]`, a resulting file would be created in the output directory (with the same name) which would contain the merged contents of both input files, alongside preserving the chronological order of each capture:

```log
[2025/03/04 14:55:55] Some body once told me
[2025/04/05 15:55:55] The world was gonna roll me
[2025/05/06 16:55:55] I ain't the sharpest tool in the shed
```

Note that captures are identified solely by if a date/time stamp is able to be parsed at the start of a line. Therefore, an incorrect format will result in no partitioning taking place.

## Usage

Merge all of the log files with the same names within the `alpha` directory and `beta` directory with the date/time format of `[%Y]` in to the `merged` output directory.

```
log-merger --inputs alpha --inputs beta --output merged
```
