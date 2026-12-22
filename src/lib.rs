use std::{fs, path::Path};

use error::Error;
// use eval::eval_program;
// use parse::parse_program;
use serde::de::DeserializeOwned;
use types::Value;

// pub mod de;
pub mod error;
// pub mod eval;
pub mod parse;
pub mod types;

// pub fn value_from_file<P>(path: P) -> Result<Value, Error>
// where
//     P: AsRef<Path>,
// {
//     let contents = fs::read_to_string(path)?;
//     let (_, p) = parse_program(&contents)?;
//     eval_program(&p)
// }

// pub fn from_file<T, P>(path: P) -> Result<T, Error>
// where
//     T: DeserializeOwned,
//     P: AsRef<Path>,
// {
//     let input = fs::read_to_string(path)?;
//     from_str(&input)
// }

// pub fn from_str<T>(input: &str) -> Result<T, Error>
// where
//     T: DeserializeOwned,
// {
//     let (_, p) = parse_program(input)?;
//     T::deserialize(eval_program(&p)?).map_err(Error::from)
// }
