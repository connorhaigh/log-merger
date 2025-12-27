use std::{
	collections::HashMap,
	error::Error,
	fmt::{self, Display},
	fs::{self, File, ReadDir},
	io::{self, Write},
	path::{Path, PathBuf},
	time::Instant,
};

use chrono::NaiveDateTime;
use clap::Parser;

#[derive(Debug, Parser)]
#[command(author, version, about, long_about)]
struct Args {
	/// Specifies the directories to search for input files
	#[arg(short, long)]
	inputs: Vec<PathBuf>,

	/// Specifies the directory to create output files
	#[arg(short, long)]
	output: PathBuf,

	/// Specifies the date/time format to chronologically identify each capture
	#[arg(short, long)]
	format: String,
}

fn main() {
	let args = Args::parse();

	match discover(args.inputs, args.output, &args.format) {
		Ok(()) => println!("Successfully merged logs."),
		Err(e) => println!("Failed to merge logs: {}.", e),
	}
}

#[derive(Debug)]
enum MergeError {
	/// Indicates that a particular input directory could not be read for its files.
	FailedToReadInputDirectory(io::Error),

	/// Indicates that a particular directory could not be read for its files.
	FailedToListInputDirectory(io::Error),

	/// Indicates that a particular input file could not be read from.
	FailedToReadInputFile(io::Error),

	/// Indicates that the output file could not be created.
	FailedToCreateOutputFile(io::Error),

	/// Indicates that the output file could not be written to.
	FailedToWriteOutputFile(io::Error),
}

/// Indicates the result of a merge operation.
type MergeResult = Result<(), MergeError>;

impl Display for MergeError {
	fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
		match self {
			Self::FailedToReadInputDirectory(e) => write!(f, "failed to read input directory [{}]", e),
			Self::FailedToListInputDirectory(e) => write!(f, "failed to list input directory files [{}]", e),
			Self::FailedToReadInputFile(e) => write!(f, "failed to read input file [{}]", e),
			Self::FailedToCreateOutputFile(e) => write!(f, "failed to create output file [{}]", e),
			Self::FailedToWriteOutputFile(e) => write!(f, "failed to write output file [{}]", e),
		}
	}
}

impl Error for MergeError {}

/// Discovers all files in the specified input directories and groups them by their base name, before merging all occurrences.
fn discover<'a, I, O>(inputs: Vec<I>, output: O, format: &'a str) -> MergeResult
where
	I: AsRef<Path>,
	O: AsRef<Path>,
{
	println!("Expanding {} input directories to paths...", inputs.len());

	// Completely flatten the directories and their files.

	let start = Instant::now();

	let dirs: Vec<ReadDir> = inputs
		.into_iter()
		.map(|d| fs::read_dir(d).map_err(MergeError::FailedToReadInputDirectory))
		.collect::<Result<Vec<_>, _>>()?;

	let paths: Vec<PathBuf> = dirs
		.into_iter()
		.flatten()
		.map(|dr| dr.map(|d| d.path()).map_err(MergeError::FailedToListInputDirectory))
		.collect::<Result<Vec<_>, _>>()?;

	println!("Expanded to {} paths in {:#?}.", paths.len(), start.elapsed());

	// Group the files by their common base name.

	let start = Instant::now();

	let occurrences = paths
		.into_iter()
		.filter(|p| p.is_file())
		.filter_map(|p| Some((p.file_name()?.to_str()?.to_string(), p)))
		.fold(HashMap::new(), |mut map, (name, path)| {
			map.entry(name).or_insert_with(Vec::new).push(path);
			map
		});

	println!("Grouped to {} occurrences in {:#?}.", occurrences.len(), start.elapsed());
	println!("Merging {} occurrences...", occurrences.len());

	for (index, (name, paths)) in occurrences.iter().enumerate() {
		println!("Merging occurrence {} of {}: [{}]...", index + 1, occurrences.len(), name);

		if let Err(e) = merge(paths, output.as_ref().join(name), format) {
			println!("Failed to merge occurrence: {}.", e);
		}
	}

	Ok(())
}

/// Merges the multiple specified input files in to the single specified output file.
fn merge<'a, I, O, IV>(inputs: IV, output: O, format: &'a str) -> MergeResult
where
	I: AsRef<Path>,
	O: AsRef<Path>,
	IV: AsRef<Vec<I>>,
{
	#[rustfmt::skip]
	let strings: Vec<String> = inputs.as_ref().into_iter()
		.inspect(|p| println!("Reading input file <{}>...", p.as_ref().display()))
		.map(|p| fs::read_to_string(p)
			.map_err(MergeError::FailedToReadInputFile)
			.map(|s| s
				.replace("\r\n", "\n")
				.replace("\r", "\n")))
		.collect::<Result<Vec<_>, _>>()?;

	#[rustfmt::skip]
	let mut captures: Vec<Capture<'_>> = strings.iter()
		.flat_map(|s| expand(s, format))
		.collect();

	// Sort the captures in to chronological order.

	captures.sort_by_key(|l| l.date_time);

	println!("Creating output file <{}>...", output.as_ref().display());

	let mut output = File::create(output).map_err(MergeError::FailedToCreateOutputFile)?;

	for capture in captures {
		writeln!(output, "{}", capture.slice).map_err(MergeError::FailedToWriteOutputFile)?;
	}

	Ok(())
}

/// Represents a capture with a date/time stamp.
struct Capture<'a> {
	slice: &'a str,
	date_time: NaiveDateTime,
}

/// Expands the specified string to captures based on a date/time stamp.
fn expand<'a, 'b>(source: &'a str, format: &'a str) -> Vec<Capture<'a>> {
	let mut results: Vec<Capture<'a>> = Vec::new();

	let mut current_date_time: Option<NaiveDateTime> = None;
	let mut current_start: Option<usize> = None;

	/// Trims the last (and only last) carriage return and/or new line from the specified string.
	fn trim_last_new_line<'a>(str: &'a str) -> &'a str {
		match str.rfind(|c| c == '\n') {
			Some(finish) => &str[..finish],
			None => str,
		}
	}

	for line in source.lines() {
		match NaiveDateTime::parse_and_remainder(line, format).ok() {
			Some((date_time, _)) => {
				let finish = (line.as_ptr() as usize) - (source.as_ptr() as usize);

				// Append the previous block, if present.

				if let (Some(date_time), Some(start)) = (current_date_time, current_start) {
					results.push(Capture {
						slice: trim_last_new_line(&source[start..finish]),
						date_time,
					});
				}

				// Create a new block.

				current_date_time = Some(date_time);
				current_start = Some(finish);
			}
			None => continue,
		}
	}

	// Append the last remaining block, if present.

	if let (Some(date_time), Some(start)) = (current_date_time, current_start) {
		results.push(Capture {
			slice: trim_last_new_line(&source[start..]),
			date_time,
		});
	}

	results
}
