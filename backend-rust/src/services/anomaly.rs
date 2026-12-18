use chrono::{DateTime, Duration, Utc};

pub struct AnomalyEvaluation {
    pub is_anomaly: bool,
    pub reason: Option<String>,
}

/// Evaluates GPS accuracy, timestamp validity, and implied travel speed (in meters & seconds).
pub fn evaluate_sighting_kinematics(
    lat: f64,
    lon: f64,
    gps_accuracy_meters: Option<f64>,
    recorded_at: DateTime<Utc>,
    prev_distance_meters: Option<f64>,
    prev_recorded_at: Option<DateTime<Utc>>,
) -> Result<AnomalyEvaluation, String> {
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err("Latitude must be [-90, 90] and longitude [-180, 180]".into());
    }

    let now = Utc::now();
    if recorded_at > now + Duration::minutes(5) {
        return Err("Sighting timestamp cannot be in the future".into());
    }

    if let Some(acc) = gps_accuracy_meters {
        if acc > 250.0 {
            return Ok(AnomalyEvaluation {
                is_anomaly: true,
                reason: Some(format!("Low GPS accuracy: {acc:.1}m (> 250m threshold)")),
            });
        }
    }

    if let (Some(dist_m), Some(prev_time)) = (prev_distance_meters, prev_recorded_at) {
        let dt_secs = (recorded_at - prev_time).num_seconds().abs().max(1) as f64;
        let speed_kmh = (dist_m / 1000.0) / (dt_secs / 3600.0);

        // Flag if dog appears to have traveled > 300m at > 18 km/h sustained speed
        if dist_m > 300.0 && speed_kmh > 18.0 {
            return Ok(AnomalyEvaluation {
                is_anomaly: true,
                reason: Some(format!(
                    "Implausible travel speed: {:.1} km/h over {:.0}m in {:.0}s",
                    speed_kmh, dist_m, dt_secs
                )),
            });
        }
    }

    Ok(AnomalyEvaluation {
        is_anomaly: false,
        reason: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn accepts_plausible_walking_movement() {
        let now = Utc::now();
        let ten_mins_ago = now - Duration::minutes(10);
        // 400m in 600s = 2.4 km/h (normal stray dog pace)
        let res = evaluate_sighting_kinematics(
            18.5204,
            73.8567,
            Some(15.0),
            now,
            Some(400.0),
            Some(ten_mins_ago),
        )
        .unwrap();

        assert!(!res.is_anomaly);
        assert!(res.reason.is_none());
    }

    #[test]
    fn flags_implausible_high_speed_jump() {
        let now = Utc::now();
        let thirty_secs_ago = now - Duration::seconds(30);
        // 13,500m in 30s = 1,620 km/h (impossible travel speed)
        let res = evaluate_sighting_kinematics(
            18.6298,
            73.7997,
            Some(10.0),
            now,
            Some(13_500.0),
            Some(thirty_secs_ago),
        )
        .unwrap();

        assert!(res.is_anomaly);
        assert!(res.reason.unwrap().contains("Implausible travel speed"));
    }

    #[test]
    fn flags_poor_gps_accuracy() {
        let res = evaluate_sighting_kinematics(
            18.5204,
            73.8567,
            Some(320.0),
            Utc::now(),
            None,
            None,
        )
        .unwrap();

        assert!(res.is_anomaly);
        assert!(res.reason.unwrap().contains("Low GPS accuracy"));
    }

    #[test]
    fn rejects_out_of_bounds_coordinates() {
        let res = evaluate_sighting_kinematics(
            95.0,
            73.8567,
            Some(10.0),
            Utc::now(),
            None,
            None,
        );
        assert!(res.is_err());
    }
}
