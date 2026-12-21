use serde::{Deserialize, Serialize};
use std::{
    fmt,
    ops::{Add, Sub},
    str::FromStr,
};

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Unit {
    Percent,
    Ratio,
    Celsius,
    Fahrenheit,
    Degrees,
    KiloPascal,
    Pascal,
    RPM,
    KilometersPerHour,
    MilesPerHour,
    GramsPerSecond,
    Volts,
    Seconds,
    Hours,
    Minutes,
    Kilometers,
    Meters,
    Miles,
    Feet,
    Milliampere,
    LitresPerHour,
    GallonsPerHour,
    NewtonMeters,
    FootPounds,
    KilogramsPerSecond,
    PartsPerMillion,
    MiligramsPerStroke,
    PSI,
    Unknown,
    #[default]
    NoData,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ParseUnitError;

impl FromStr for Unit {
    type Err = ParseUnitError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "%" => Ok(Unit::Percent),
            "ratio" => Ok(Unit::Ratio),
            "°C" => Ok(Unit::Celsius),
            "°F" => Ok(Unit::Fahrenheit),
            "°" => Ok(Unit::Degrees),
            "kPa" => Ok(Unit::KiloPascal),
            "Pa" => Ok(Unit::Pascal),
            "RPM" => Ok(Unit::RPM),
            "km/h" => Ok(Unit::KilometersPerHour),
            "g/s" => Ok(Unit::GramsPerSecond),
            "V" => Ok(Unit::Volts),
            "s" => Ok(Unit::Seconds),
            "h" => Ok(Unit::Hours),
            "mins" => Ok(Unit::Minutes),
            "km" => Ok(Unit::Kilometers),
            "mA" => Ok(Unit::Milliampere),
            "L/h" => Ok(Unit::LitresPerHour),
            "Nm" => Ok(Unit::NewtonMeters),
            "Kg/s" => Ok(Unit::KilogramsPerSecond),
            "ppm" => Ok(Unit::PartsPerMillion),
            "mg/stroke" => Ok(Unit::MiligramsPerStroke),
            "PSI" => Ok(Unit::PSI),
            "mph" => Ok(Unit::MilesPerHour),
            "m" => Ok(Unit::Meters),
            "mi" => Ok(Unit::Miles),
            "ft" => Ok(Unit::Feet),
            "gal/h" => Ok(Unit::GallonsPerHour),
            "ft-lb" => Ok(Unit::FootPounds),
            _ => Err(ParseUnitError),
        }
    }
}

impl Unit {
    pub fn as_str(&self) -> &'static str {
        match self {
            Unit::Percent => "%",
            Unit::Ratio => "",
            Unit::Celsius => "°C",
            Unit::Fahrenheit => "°F",
            Unit::Degrees => "°",
            Unit::KiloPascal => "kPa",
            Unit::Pascal => "Pa",
            Unit::RPM => "RPM",
            Unit::KilometersPerHour => "km/h",
            Unit::GramsPerSecond => "g/s",
            Unit::Volts => "V",
            Unit::Seconds => "s",
            Unit::Hours => "h",
            Unit::Minutes => "mins",
            Unit::Kilometers => "km",
            Unit::Milliampere => "mA",
            Unit::LitresPerHour => "L/h",
            Unit::NewtonMeters => "Nm",
            Unit::KilogramsPerSecond => "Kg/s",
            Unit::PartsPerMillion => "ppm",
            Unit::MiligramsPerStroke => "mg/stroke",
            Unit::PSI => "PSI",
            Unit::MilesPerHour => "mph",
            Unit::Meters => "m",
            Unit::Miles => "mi",
            Unit::Feet => "ft",
            Unit::GallonsPerHour => "gal/h",
            Unit::FootPounds => "ft-lb",
            Unit::NoData => "NO DATA",
            Unit::Unknown => "",
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Scalar {
    pub value: f32,
    pub unit: Unit,
}

impl fmt::Display for Scalar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.unit == Unit::NoData {
            return write!(f, "NO DATA");
        }

        write!(f, "{}{}", self.value, self.unit.as_str())
    }
}

// Doesn't matter what unit you are using.
impl Sub for Scalar {
    type Output = Scalar;

    fn sub(self, other: Self) -> Self::Output {
        Scalar::new(self.value - other.value, self.unit, None)
    }
}

// Doesn't matter what unit you are using.
impl Add for Scalar {
    type Output = Scalar;

    fn add(self, other: Self) -> Self::Output {
        Scalar::new(self.value + other.value, self.unit, None)
    }
}

/// The international mile, exactly.
const KILOMETERS_PER_MILE: f32 = 1.609344;

/// Metres in one of a distance unit. The foot is 0.3048 m exactly.
fn meters_in(unit: Unit) -> Option<f32> {
    match unit {
        Unit::Meters => Some(1.0),
        Unit::Kilometers => Some(1000.0),
        Unit::Miles => Some(KILOMETERS_PER_MILE * 1000.0),
        Unit::Feet => Some(0.3048),
        _ => None,
    }
}

impl Scalar {
    pub fn convert(&self, target_unit: Unit) -> Option<Self> {
        use Unit::*;

        match (&self.unit, target_unit) {
            // Speed
            (KilometersPerHour, MilesPerHour) => {
                Some(Scalar::new(self.value / KILOMETERS_PER_MILE, MilesPerHour, None))
            }
            (MilesPerHour, KilometersPerHour) => {
                Some(Scalar::new(self.value * KILOMETERS_PER_MILE, KilometersPerHour, None))
            }

            // Distance: any one to any other, through metres
            (from, to) if from != &to && meters_in(*from).is_some() && meters_in(to).is_some() => {
                Some(Scalar::new(self.value * meters_in(*from)? / meters_in(to)?, to, None))
            }

            // Temperature
            (Celsius, Fahrenheit) => Some(Scalar::new((self.value * 1.8) + 32.0, Fahrenheit, None)),
            (Fahrenheit, Celsius) => Some(Scalar::new((self.value - 32.0) / 1.8, Celsius, None)),

            // Time
            (Seconds, Minutes) => Some(Scalar::new(self.value / 60.0, Minutes, None)),
            (Seconds, Hours) => Some(Scalar::new(self.value / 3600.0, Hours, None)),
            (Minutes, Seconds) => Some(Scalar::new(self.value * 60.0, Seconds, None)),
            (Minutes, Hours) => Some(Scalar::new(self.value / 60.0, Hours, None)),
            (Hours, Seconds) => Some(Scalar::new(self.value * 3600.0, Seconds, None)),
            (Hours, Minutes) => Some(Scalar::new(self.value * 60.0, Minutes, None)),

            // Volume
            (LitresPerHour, GallonsPerHour) => {
                Some(Scalar::new(self.value * 0.264172, GallonsPerHour, None))
            }
            (GallonsPerHour, LitresPerHour) => {
                Some(Scalar::new(self.value / 0.264172, LitresPerHour, None))
            }

            // Energy
            (NewtonMeters, FootPounds) => Some(Scalar::new(self.value * 0.73756, FootPounds, None)),
            (FootPounds, NewtonMeters) => {
                Some(Scalar::new(self.value / 0.73756, NewtonMeters, None))
            }

            // Pressure
            (KiloPascal, PSI) => Some(Scalar::new(self.value / 6.895, Unit::PSI, None)),
            (PSI, KiloPascal) => Some(Scalar::new(self.value * 6.895, Unit::KiloPascal, None)),
            (KiloPascal, Pascal) => Some(Scalar::new(self.value * 1000.0, Unit::Pascal, None)),
            (Pascal, KiloPascal) => Some(Scalar::new(self.value / 1000.0, Unit::KiloPascal, None)),

            (NoData, _) => None,
            (from, to) if *from == to => Some(self.clone()),
            (_, _) => None,
        }
    }

    pub fn new(value: f32, unit: Unit, preferences: Option<UnitPreferences>) -> Self {
        if let Some(preferences) = preferences {
            let target_unit = *match &unit {
                Unit::KilometersPerHour | Unit::MilesPerHour => preferences.speed(),
                Unit::Kilometers | Unit::Miles | Unit::Meters | Unit::Feet => {
                    preferences.distance()
                }
                // Not degrees: an angle is not a temperature.
                Unit::Celsius | Unit::Fahrenheit => preferences.temp(),
                Unit::NewtonMeters | Unit::FootPounds => preferences.torque(),
                Unit::KiloPascal | Unit::Pascal | Unit::PSI => preferences.pressure(),
                Unit::LitresPerHour | Unit::GallonsPerHour => preferences.flow_rate(),
                _ => &unit,
            };

            if target_unit != unit {
                if let Some(converted) = Scalar::new(value, unit, None).convert(target_unit) {
                    return converted;
                }
            }

            // unit is already target unit
            return Self { value, unit };
        }

        Self { value, unit }
    }

    pub fn no_data() -> Self {
        Self {
            value: 0.0,
            unit: Unit::NoData,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitPreferences {
    speed: Unit,
    distance: Unit,
    temperature: Unit,
    torque: Unit,
    pressure: Unit,
    flow_rate: Unit,
}

impl Default for UnitPreferences {
    /// Default global unit preferences
    /// The defaults can be changed here.
    fn default() -> Self {
        Self {
            speed: Unit::KilometersPerHour,
            distance: Unit::Kilometers,
            temperature: Unit::Celsius,
            torque: Unit::NewtonMeters,
            pressure: Unit::KiloPascal,
            flow_rate: Unit::LitresPerHour,
        }
    }
}

impl UnitPreferences {
    pub fn speed(&self) -> &Unit {
        &self.speed
    }
    pub fn distance(&self) -> &Unit {
        &self.distance
    }
    pub fn temp(&self) -> &Unit {
        &self.temperature
    }
    pub fn torque(&self) -> &Unit {
        &self.torque
    }
    pub fn pressure(&self) -> &Unit {
        &self.pressure
    }
    pub fn flow_rate(&self) -> &Unit {
        &self.flow_rate
    }
    pub fn set_speed(&mut self, new: Unit) {
        self.speed = new;
    }
    pub fn set_distance(&mut self, new: Unit) {
        self.distance = new;
    }
    pub fn set_temp(&mut self, new: Unit) {
        self.temperature = new;
    }
    pub fn set_torque(&mut self, new: Unit) {
        self.torque = new;
    }
    pub fn set_pressure(&mut self, new: Unit) {
        self.pressure = new;
    }
    pub fn set_flow_rate(&mut self, new: Unit) {
        self.flow_rate = new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn converted(value: f32, from: Unit, to: Unit) -> f32 {
        Scalar::new(value, from, None).convert(to).unwrap().value
    }

    fn close(a: f32, b: f32) -> bool {
        // f32 keeps about 7 digits, so big values get a little more room.
        (a - b).abs() < 0.01_f32.max(b.abs() * 1e-6)
    }

    #[test]
    fn fahrenheit_to_celsius() {
        assert!(close(
            converted(212.0, Unit::Fahrenheit, Unit::Celsius),
            100.0
        ));
        assert!(close(converted(32.0, Unit::Fahrenheit, Unit::Celsius), 0.0));
        assert!(close(
            converted(-40.0, Unit::Fahrenheit, Unit::Celsius),
            -40.0
        ));
    }

    #[test]
    fn celsius_round_trips_through_fahrenheit() {
        let f = converted(88.0, Unit::Celsius, Unit::Fahrenheit);
        assert!(close(converted(f, Unit::Fahrenheit, Unit::Celsius), 88.0));
    }

    #[test]
    fn kilometers_to_feet() {
        assert!(close(converted(1.0, Unit::Kilometers, Unit::Feet), 3280.84));
        assert!(close(converted(3280.84, Unit::Feet, Unit::Kilometers), 1.0));
    }

    #[test]
    fn miles_are_exact() {
        // 1.609 put 100,000 km at 62,150 mi, 13 mi too many.
        assert!(close(converted(100_000.0, Unit::Kilometers, Unit::Miles), 62_137.12));
        assert!(close(converted(62_137.12, Unit::Miles, Unit::Kilometers), 100_000.0));
        assert!(close(converted(100.0, Unit::MilesPerHour, Unit::KilometersPerHour), 160.9344));
        assert!(close(converted(160.9344, Unit::KilometersPerHour, Unit::MilesPerHour), 100.0));
    }

    #[test]
    fn every_distance_unit_converts_to_every_other() {
        assert!(close(converted(1.0, Unit::Miles, Unit::Feet), 5280.0));
        assert!(close(converted(1.0, Unit::Miles, Unit::Meters), 1609.344));
        assert!(close(converted(5280.0, Unit::Feet, Unit::Miles), 1.0));
        assert!(close(converted(1000.0, Unit::Feet, Unit::Meters), 304.8));
        assert!(close(converted(1609.344, Unit::Meters, Unit::Miles), 1.0));
        assert!(close(converted(250.0, Unit::Meters, Unit::Kilometers), 0.25));
        assert_eq!(converted(7.0, Unit::Meters, Unit::Meters), 7.0);
    }

    #[test]
    fn distance_follows_the_preference() {
        let mut preferences = UnitPreferences::default();
        preferences.set_distance(Unit::Miles);
        let odometer = Scalar::new(160_934.4, Unit::Kilometers, Some(preferences));
        assert_eq!(odometer.unit, Unit::Miles);
        assert!(close(odometer.value, 100_000.0));
        preferences.set_speed(Unit::MilesPerHour);
        let speed = Scalar::new(100.0, Unit::KilometersPerHour, Some(preferences));
        assert_eq!(speed.unit, Unit::MilesPerHour);
        assert!(close(speed.value, 62.137));
    }

    #[test]
    fn angles_ignore_the_temperature_preference() {
        for temperature in [Unit::Celsius, Unit::Fahrenheit] {
            let mut preferences = UnitPreferences::default();
            preferences.set_temp(temperature);
            let timing = Scalar::new(12.5, Unit::Degrees, Some(preferences));
            assert_eq!((timing.value, timing.unit), (12.5, Unit::Degrees));
        }
        let mut preferences = UnitPreferences::default();
        preferences.set_temp(Unit::Fahrenheit);
        assert_eq!(Scalar::new(100.0, Unit::Celsius, Some(preferences)).unit, Unit::Fahrenheit);
    }
}
