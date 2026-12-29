//! Where Honda and Acura cars differ. They speak the standard language (UDS) from about
//! 2006 on, but at 29 bit addresses, and the engine's computer isn't always at the same
//! one. Older ones use Honda's own protocol, which an ELM327 can't speak.
//!
//! The addresses are those of github.com/commaai/opendbc (car/honda) and
//! github.com/OBDb, both read from real cars.

use crate::maker::Request;

/// Which of these is the engine's depends on the model, not on the make. What it answers
/// is laid out the same at all three.
pub const ENGINES: [&str; 3] = ["10", "11", "0E"];

/// The computers besides the engine's that a car may have.
const OTHERS: [&str; 14] = ["0B", "1D", "1E", "26", "28", "2A", "2B", "30", "53", "60", "61", "B0", "B5", "EF"];

pub fn makes(make: &str) -> bool {
    ["Honda", "Acura"].contains(&make)
}

pub fn computers() -> impl Iterator<Item = &'static str> {
    ENGINES.into_iter().chain(OTHERS)
}

/// The engine address a request goes to, if it is for one.
pub fn engine(request: &Request) -> Option<&'static str> {
    ENGINES.into_iter().find(|address| request.to == Request::wide(address, "").to)
}
