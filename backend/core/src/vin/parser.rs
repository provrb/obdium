use sqlite::Connection;
use std::cell::OnceCell;
use thiserror::Error;

use crate::vin::{vpic_db_path, ElementId};

#[derive(Debug, Error)]
pub enum Error {
    #[error("Connection to VPIC database failed.")]
    VPICConnectFailed,
    #[error("Not connected to VPIC database.")]
    VPICNoConnection,
    #[error("No lookup table for element id {0:?}.")]
    VPICNoLookupTable(ElementId),
    #[error("When querying VPIC database - Query: {0}.")]
    VPICQueryError(&'static str),
    #[error("When converting attribute id to data type.")]
    ParseError,
    #[error("VIN length invalid. Must be 17 characters.")]
    InvalidVinLength,
    #[error("When calculating VIN WMI.")]
    WMIError,
    #[error("When calculating model year from VIN.")]
    ModelYearError,
    #[error("No results found for query {0}.")]
    NoResultsFound(&'static str),
    #[error("VIN schema ID invalid.")]
    InvalidVinSchemaId,
    #[error("Model year is invalid.")]
    InvalidModelYear,
    #[error("More than one model year fits the available vehicle evidence.")]
    AmbiguousModelYear,
    #[error("Conflicting vehicle attribute definitions.")]
    AmbiguousVehicleDefinition,
    #[error("Vehicle spec schema ID is invalid.")]
    InvalidVSpecSchemaId,
    #[error("Vehicle spec pattern ID is invalid.")]
    InvalidVSpecPatternId,
    #[error("Invalid VIN character: '{ch}' at position '{pos}'. {msg}")]
    InvalidCharacter {
        ch: char,
        pos: usize,
        msg: &'static str,
    },
    #[error("Check digit does not calculate properly. Expected '{expected}', Found '{found}'")]
    InvalidCheckDigit { expected: char, found: char },
}

#[derive(Default)]
pub struct VIN {
    pub(crate) vpic_db_con: Option<sqlite::Connection>,

    /// Caches. These values should not change
    /// once a VIN structure is initialized.
    pub(crate) vin: OnceCell<String>,
    pub(crate) wmi: OnceCell<String>,
    pub(crate) key_cache: OnceCell<String>,
    pub(crate) wmi_id: OnceCell<i64>,
    pub(crate) vin_schema_id: OnceCell<i64>,
    pub(crate) vspec_schema_id: OnceCell<i64>,
    pub(crate) vspec_pattern_id: OnceCell<i64>,
}

impl PartialEq for VIN {
    fn eq(&self, other: &Self) -> bool {
        self.vin == other.vin
    }
}

impl VIN {
    pub fn new<T>(vin: T) -> Result<Self, Error>
    where
        T: Into<String> + std::fmt::Debug,
    {
        let vin_string = vin.into();
        if vin_string.len() != 17 {
            return Err(Error::InvalidVinLength);
        }

        // WMI and descriptor extraction use fixed byte offsets.
        for (pos, ch) in vin_string.chars().enumerate() {
            if !"ABCDEFGHJKLMNPRSTUVWXYZ0123456789".contains(ch) {
                return Err(Error::InvalidCharacter {
                    ch,
                    pos,
                    msg: "VIN must contain only permitted uppercase letters and digits.",
                });
            }
        }

        let mut _vin = Self::default();
        match _vin.vin.set(vin_string) {
            Ok(()) => (),
            Err(err) => {
                panic!("panic when creating new vin. call to OnceCell::set failed. error {err}");
            }
        }

        _vin.get_wmi();

        if _vin.connect_to_vpic_db().is_err() {
            println!("Error connecting to VPIC database. Features are limited.");
        }

        Ok(_vin)
    }

    pub fn get_vin(&self) -> &str {
        match self.vin.get() {
            Some(vin) => vin,
            _ => panic!("tried getting gin on 'none' type."),
        }
    }

    fn get_transliteration(ch: &char, ch_index: usize) -> Result<u8, Error> {
        // Numeric digits use their own digits as transliteration
        if ch.is_numeric() {
            return Ok(ch.to_digit(10).unwrap() as u8);
        }

        match ch {
            'A' | 'J' => Ok(1),
            'B' | 'K' | 'S' => Ok(2),
            'C' | 'L' | 'T' => Ok(3),
            'D' | 'M' | 'U' => Ok(4),
            'E' | 'N' | 'V' => Ok(5),
            'F' | 'W' => Ok(6),
            'G' | 'P' | 'X' => Ok(7),
            'H' | 'Y' => Ok(8),
            'R' | 'Z' => Ok(9),
            _ => Err(Error::InvalidCharacter {
                ch: *ch,
                pos: ch_index,
                msg: "Unexpected character when transliterating.",
            }),
        }
    }

    fn get_weight(char_position: usize) -> u8 {
        match char_position {
            1 | 11 => 8,
            2 | 12 => 7,
            3 | 13 => 6,
            4 | 14 => 5,
            5 | 15 => 4,
            6 | 16 => 3,
            7 | 17 => 2,
            8 => 10,
            9 => 0,
            10 => 9,
            _ => 0,
        }
    }

    pub fn checksum(&self) -> Result<char, Error> {
        // transliterate
        // multiply each number by its weight
        // sum the products
        // divide the sum by 11 and take the remainder for the check digit

        let vin = self.get_vin();
        let mut products = Vec::new();

        // 1. Transliterate
        //    - Convert character to its number representation
        // 2. Get weight
        //    - Get the weight of the character based on its index in the vin
        //    - We add one since index starts at 0
        for (index, ch) in vin.chars().enumerate() {
            let trans = VIN::get_transliteration(&ch, index)?;
            let weight = VIN::get_weight(index + 1);
            products.push((trans * weight) as u16);
        }

        // Take sum and mod the sum by 11.
        // If the remainder is 10, check digit is X,
        // otherwise it is the remainder.
        let sum: u16 = products.iter().sum();
        let check_digit = (sum % 11) as u8;
        let check_char = if check_digit == 10 {
            'X'
        } else {
            char::from_digit(check_digit as u32, 10).unwrap()
        };

        // Check if the check digit in the vin
        // is the calculated check digit.
        // If not, throw an error.
        // If so, return the check digit.

        // Ninth character in the vin is the check digit
        let check_char_from_vin = vin.chars().nth(8).unwrap();
        if check_char_from_vin == check_char {
            Ok(check_char_from_vin)
        } else {
            Err(Error::InvalidCheckDigit {
                expected: check_char,
                found: check_char_from_vin,
            })
        }
    }

    /*
       declare
       @descriptor varchar(17) = dbo.fVinDescriptor(@vin)

       if LEN(@vin) > 3
       Begin
           set @keys = SUBSTRING(@vin, 4, 5)
           if LEN(@vin) > 9
               set @keys  = @keys + '|' + SUBSTRING(@vin, 10, 8)
       end
    */
    pub fn as_key(&self) -> &str {
        self.key_cache.get_or_init(|| {
            let vin = self.get_vin();
            if vin.len() != 17 {
                return String::new();
            }

            let mut key = String::with_capacity(13);
            key.push_str(&vin[3..8]);
            key.push('|');
            key.push_str(&vin[9..17]);
            key
        })
    }

    pub fn is_connected(&self) -> bool {
        self.vpic_db_con.is_some()
    }

    pub(crate) fn vpic_connection(&self) -> Result<&Connection, Error> {
        self.vpic_db_con.as_ref().ok_or(Error::VPICConnectFailed)
    }

    pub(crate) fn connect_to_vpic_db(&mut self) -> Result<&Connection, Error> {
        if self.vpic_db_con.is_none() {
            if let Some(vpic_db_path) = vpic_db_path() {
                return self.connect_to_vpic_db_at(&vpic_db_path);
            }
        }

        self.vpic_connection()
    }

    fn connect_to_vpic_db_at(
        &mut self,
        database_path: &std::path::Path,
    ) -> Result<&Connection, Error> {
        if self.vpic_db_con.is_none() {
            // The first-run installer owns publication of the database.
            // A VIN lookup must never create or modify its destination.
            let metadata =
                std::fs::symlink_metadata(database_path).map_err(|_| Error::VPICConnectFailed)?;
            if !metadata.file_type().is_file() {
                return Err(Error::VPICConnectFailed);
            }
            match Connection::open_with_flags(
                database_path,
                sqlite::OpenFlags::new().with_read_only(),
            ) {
                Ok(connection) => self.vpic_db_con = Some(connection),
                Err(error) => {
                    println!("error: {error}");
                    return Err(Error::VPICConnectFailed);
                }
            }
        }

        self.vpic_connection()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    struct DatabaseFixture(PathBuf);

    impl DatabaseFixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "obdium-vpic-reader-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn database(&self) -> PathBuf {
            self.0.join("vpic.sqlite")
        }
    }

    impl Drop for DatabaseFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn vpic_lookup_before_install_does_not_create_destination_and_can_retry() {
        let fixture = DatabaseFixture::new();
        let path = fixture.database();
        let mut vin = VIN::default();

        assert!(matches!(
            vin.connect_to_vpic_db_at(&path),
            Err(Error::VPICConnectFailed)
        ));
        assert!(!vin.is_connected());
        assert!(!path.exists());

        let writer = Connection::open(&path).unwrap();
        writer
            .execute("CREATE TABLE fixture (value INTEGER); INSERT INTO fixture VALUES (42);")
            .unwrap();
        drop(writer);

        let reader = vin.connect_to_vpic_db_at(&path).unwrap();
        reader.execute("SELECT value FROM fixture;").unwrap();
        assert!(reader.execute("INSERT INTO fixture VALUES (99);").is_err());
        assert!(vin.is_connected());
    }

    #[test]
    fn rejects_non_file_vpic_destination() {
        let fixture = DatabaseFixture::new();
        let mut vin = VIN::default();
        assert!(matches!(
            vin.connect_to_vpic_db_at(&fixture.0),
            Err(Error::VPICConnectFailed)
        ));
        assert!(!vin.is_connected());
    }

    #[test]
    fn rejects_non_ascii_before_wmi_or_database_lookup() {
        for (vin, expected_ch, expected_pos) in [
            ("AAéAAAAAAAAAAAAA", 'é', 2),
            ("AA²AAAAAAAAAAAAA", '²', 2),
            ("AB9AAAAAAAéAAAAA", 'é', 10),
        ] {
            assert_eq!(vin.len(), 17);
            assert!(matches!(
                VIN::new(vin),
                Err(Error::InvalidCharacter { ch, pos, .. })
                    if ch == expected_ch && pos == expected_pos
            ));
        }
    }

    #[test]
    fn rejects_forbidden_ascii_before_catalogue_lookup() {
        for ch in ['I', 'O', 'Q', 'a', ' ', '-', '\n'] {
            let vin = format!("ABC{ch}23456W1234567");
            assert!(matches!(
                VIN::new(vin),
                Err(Error::InvalidCharacter { ch: invalid, pos: 3, .. }) if invalid == ch
            ));
        }
    }

    #[test]
    fn incorrect_byte_length_retains_existing_error() {
        assert!(matches!(VIN::new("AAé"), Err(Error::InvalidVinLength)));
    }
}
