//! Lafz core: speech in, finished writing out.
//! `asr` turns audio into words with tinyasr, `format` turns those words into clean text, `translit` writes Hindi in
//! the Roman spelling people actually type.
pub mod asr;
pub mod audio;
pub mod clauses;
pub mod compose;
pub mod devanagari;
pub mod format;
pub mod grammar;
pub mod hindi;
pub mod numbers;
pub mod slips;
pub mod token;
pub mod translate;
pub mod translit;
pub mod words;
