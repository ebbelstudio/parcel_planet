//! Daily rotating JSON-lines files `logs/<program>-<date>.jsonl`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use time::Date;

/// Flush at least this often even when only low-severity lines arrive.
const FLUSH_INTERVAL: Duration = Duration::from_millis(500);

pub(crate) struct RollingFile {
    dir: PathBuf,
    program: String,
    max_files: usize,
    current: Option<(Date, BufWriter<File>)>,
    last_flush: Instant,
}

impl RollingFile {
    pub(crate) fn new(dir: PathBuf, program: String, max_files: usize) -> Self {
        Self {
            dir,
            program,
            max_files: max_files.max(1),
            current: None,
            last_flush: Instant::now(),
        }
    }

    pub(crate) fn path_for(dir: &Path, program: &str, date: Date) -> PathBuf {
        dir.join(format!("{program}-{date}.jsonl"))
    }

    /// Appends one line. `urgent` lines (warnings, errors) are flushed immediately so that
    /// they survive a crash.
    pub(crate) fn write_line(&mut self, date: Date, line: &[u8], urgent: bool) -> io::Result<()> {
        if self.current.as_ref().is_none_or(|(open, _)| *open != date) {
            self.rotate(date)?;
        }
        let Some((_, writer)) = self.current.as_mut() else {
            return Err(io::Error::other("log file not open"));
        };
        writer.write_all(line)?;
        writer.write_all(b"\n")?;
        if urgent || self.last_flush.elapsed() >= FLUSH_INTERVAL {
            writer.flush()?;
            self.last_flush = Instant::now();
        }
        Ok(())
    }

    pub(crate) fn flush(&mut self) -> io::Result<()> {
        match self.current.as_mut() {
            Some((_, writer)) => writer.flush(),
            None => Ok(()),
        }
    }

    fn rotate(&mut self, date: Date) -> io::Result<()> {
        if let Some((_, mut old)) = self.current.take() {
            old.flush()?;
        }
        fs::create_dir_all(&self.dir)?;
        let path = Self::path_for(&self.dir, &self.program, date);
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        self.current = Some((date, BufWriter::with_capacity(64 * 1024, file)));
        self.prune()
    }

    /// Keeps the newest `max_files` files of this program. Dates sort lexically.
    fn prune(&self) -> io::Result<()> {
        let prefix = format!("{}-", self.program);
        let mut files: Vec<PathBuf> = fs::read_dir(&self.dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|name| {
                        name.strip_prefix(&prefix)
                            .and_then(|rest| rest.strip_suffix(".jsonl"))
                            .is_some_and(|date| date.len() == 10)
                    })
            })
            .collect();
        files.sort();
        let excess = files.len().saturating_sub(self.max_files);
        for path in &files[..excess] {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

impl Drop for RollingFile {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn rotates_per_day_and_prunes_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = RollingFile::new(dir.path().to_path_buf(), "pp-headless".into(), 2);
        // A file of another program must never be touched.
        fs::write(dir.path().join("pp-client-2026-01-01.jsonl"), "x\n").unwrap();
        for (day, text) in [
            (date!(2026 - 12 - 05), "a"),
            (date!(2026 - 12 - 06), "b"),
            (date!(2026 - 12 - 07), "c"),
        ] {
            file.write_line(day, text.as_bytes(), true).unwrap();
        }
        file.write_line(date!(2026 - 12 - 07), b"d", false).unwrap();
        file.flush().unwrap();
        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "pp-client-2026-01-01.jsonl",
                "pp-headless-2026-12-06.jsonl",
                "pp-headless-2026-12-07.jsonl"
            ]
        );
        let today = fs::read_to_string(dir.path().join("pp-headless-2026-12-07.jsonl")).unwrap();
        assert_eq!(today, "c\nd\n");
    }
}
