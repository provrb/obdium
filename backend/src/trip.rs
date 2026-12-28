//! Estimated fuel use and trip totals, worked out from the readings.
//!
//! Cars without a mass air flow sensor get their air flow from the
//! "speed-density" estimate: the volume the engine draws each second, at the
//! pressure and temperature in the intake manifold. Treat the results as
//! estimates: they assume a fixed volumetric efficiency and a stoichiometric
//! mixture, and ignore fuel cut-off while coasting.

/// Share of the displacement that is really filled with air. A typical value
/// for a naturally aspirated petrol engine.
const VOLUMETRIC_EFFICIENCY: f32 = 0.80;
/// Grams of air burned per gram of petrol.
const AIR_FUEL_RATIO: f32 = 14.7;
/// Grams of petrol in a litre.
const PETROL_GRAMS_PER_LITRE: f32 = 745.0;
/// Specific gas constant of air, J/(g*K).
const AIR_GAS_CONSTANT: f32 = 0.287;
/// Longest gap between two samples that is still counted. Anything longer
/// means polling was paused, so what happened in between is unknown.
const MAX_STEP_SECONDS: f32 = 10.0;

/// Air flow in g/s of a four-stroke engine, from the intake manifold pressure
/// (kPa) and temperature (°C).
pub fn speed_density_air_flow(rpm: f32, map_kpa: f32, intake_c: f32, displacement_l: f32) -> f32 {
    // Half the displacement is drawn in per revolution.
    let litres_per_second = displacement_l * rpm / 120.0 * VOLUMETRIC_EFFICIENCY;
    map_kpa * litres_per_second / (AIR_GAS_CONSTANT * (intake_c + 273.15))
}

/// Petrol burned in litres per hour for an air flow in g/s.
pub fn fuel_litres_per_hour(air_grams_per_second: f32) -> f32 {
    air_grams_per_second / AIR_FUEL_RATIO / PETROL_GRAMS_PER_LITRE * 3600.0
}

/// Totals since the connection was made.
#[derive(Debug, Default, Clone, Copy)]
pub struct Trip {
    pub seconds: f32,
    pub distance_km: f32,
    pub fuel_l: f32,
}

impl Trip {
    /// Adds `seconds` spent at this speed and fuel rate.
    pub fn add(&mut self, seconds: f32, speed_kmh: f32, litres_per_hour: f32) {
        if !(seconds > 0.0 && seconds <= MAX_STEP_SECONDS) {
            return;
        }
        self.seconds += seconds;
        self.distance_km += speed_kmh * seconds / 3600.0;
        self.fuel_l += litres_per_hour * seconds / 3600.0;
    }

    pub fn average_speed_kmh(&self) -> Option<f32> {
        (self.seconds > 0.0).then(|| self.distance_km / self.seconds * 3600.0)
    }

    /// Kilometres per litre, once there is enough driving to mean something.
    pub fn km_per_litre(&self) -> Option<f32> {
        (self.distance_km >= 0.1 && self.fuel_l > 0.0).then(|| self.distance_km / self.fuel_l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idling_two_litre_engine_burns_about_a_litre_an_hour() {
        // Readings from the 2003 CR-V at idle.
        let air = speed_density_air_flow(700.0, 34.0, 55.0, 2.0);
        assert!((3.0..4.0).contains(&air), "{air}");
        let fuel = fuel_litres_per_hour(air);
        assert!((0.9..1.4).contains(&fuel), "{fuel}");
    }

    #[test]
    fn totals_add_up() {
        let mut trip = Trip::default();
        for _ in 0..360 {
            trip.add(2.0, 60.0, 5.0);
        }
        assert!((trip.distance_km - 12.0).abs() < 0.01);
        assert!((trip.fuel_l - 1.0).abs() < 0.01);
        assert!((trip.average_speed_kmh().unwrap() - 60.0).abs() < 0.1);
        assert!((trip.km_per_litre().unwrap() - 12.0).abs() < 0.1);
    }

    #[test]
    fn long_gaps_and_short_trips_are_not_guessed() {
        let mut trip = Trip::default();
        trip.add(60.0, 100.0, 8.0);
        assert_eq!(trip.distance_km, 0.0);
        assert_eq!(trip.average_speed_kmh(), None);
        assert_eq!(trip.km_per_litre(), None);
    }
}
