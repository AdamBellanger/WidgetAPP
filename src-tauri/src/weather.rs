//! Weather from Open-Meteo (no key, no account). All network access happens here, never in
//! the webviews. Reports are cached for 15 minutes in memory and on disk, and the last known
//! report is served (flagged `stale`) when the network is unavailable.

use crate::config::write_atomic;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::Mutex;

const FRESH_MS: i64 = 15 * 60 * 1000;
const GEOCODE_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
/// OpenStreetMap reverse geocoding, only to name the place found by Windows location.
const REVERSE_URL: &str = "https://nominatim.openstreetmap.org/reverse";
const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub admin1: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Current {
    pub temperature: f64,
    pub apparent: f64,
    pub humidity: f64,
    pub wind: f64,
    pub code: u32,
    pub is_day: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: String,
    pub code: u32,
    pub max: f64,
    pub min: f64,
    pub precipitation: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hour {
    pub time: String,
    pub temperature: f64,
    pub code: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub place: Place,
    pub unit: String,
    pub current: Current,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheEntry {
    fetched_at: i64,
    report: Report,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherResponse {
    pub report: Report,
    /// Unix milliseconds of the network fetch.
    pub fetched_at: i64,
    /// True when the network failed and this is the last known report.
    pub stale: bool,
    /// True when the report is for the Windows position rather than a typed city.
    pub here: bool,
}

pub struct WeatherService {
    client: reqwest::Client,
    geocode_url: String,
    reverse_url: String,
    forecast_url: String,
    cache_path: PathBuf,
    cache: Mutex<Option<HashMap<String, CacheEntry>>>,
}

impl WeatherService {
    pub fn new(cache_path: PathBuf) -> Self {
        Self::with_endpoints(cache_path, GEOCODE_URL, REVERSE_URL, FORECAST_URL)
    }

    fn with_endpoints(
        cache_path: PathBuf,
        geocode_url: &str,
        reverse_url: &str,
        forecast_url: &str,
    ) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("DeskWidgets/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();
        Self {
            client,
            geocode_url: geocode_url.into(),
            reverse_url: reverse_url.into(),
            forecast_url: forecast_url.into(),
            cache_path,
            cache: Mutex::new(None),
        }
    }

    async fn geocode(&self, query: &str) -> Result<Place, String> {
        let (name, filter) = split_query(query);
        if name.is_empty() {
            return Err("not_found".into());
        }
        let resp: GeoResponse = self
            .client
            .get(&self.geocode_url)
            .query(&[
                ("name", name),
                ("count", "10"),
                ("language", "fr"),
                ("format", "json"),
            ])
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|_| "offline".to_string())?
            .json()
            .await
            .map_err(|_| "bad_response".to_string())?;
        pick_place(resp.results.unwrap_or_default(), filter).ok_or_else(|| "not_found".into())
    }

    /// Name the place at (`lat`, `lon`). Never fails: without a name the widget says "Ma position".
    async fn reverse(&self, lat: f64, lon: f64) -> Place {
        let lat_s = lat.to_string();
        let lon_s = lon.to_string();
        let found = async {
            self.client
                .get(&self.reverse_url)
                .query(&[
                    ("lat", lat_s.as_str()),
                    ("lon", lon_s.as_str()),
                    ("format", "jsonv2"),
                    ("zoom", "10"),
                    ("accept-language", "fr"),
                ])
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?
                .json::<ReverseResponse>()
                .await
                .ok()
        }
        .await;
        place_from_reverse(found, lat, lon)
    }

    async fn forecast(&self, place: &Place, unit: &str) -> Result<Report, String> {
        let lat = place.latitude.to_string();
        let lon = place.longitude.to_string();
        let text = self
            .client
            .get(&self.forecast_url)
            .query(&[
                ("latitude", lat.as_str()),
                ("longitude", lon.as_str()),
                (
                    "current",
                    "temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day",
                ),
                ("hourly", "temperature_2m,weather_code"),
                (
                    "daily",
                    "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max",
                ),
                ("timezone", "auto"),
                ("forecast_days", "6"),
                ("forecast_hours", "12"),
                ("temperature_unit", unit),
                ("wind_speed_unit", "kmh"),
            ])
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|_| "offline".to_string())?
            .text()
            .await
            .map_err(|_| "offline".to_string())?;
        let (current, hourly, daily) = parse_forecast(&text)?;
        Ok(Report {
            place: place.clone(),
            unit: unit.to_string(),
            current,
            hourly,
            daily,
        })
    }

    async fn load_cache(&self) -> tokio::sync::MutexGuard<'_, Option<HashMap<String, CacheEntry>>> {
        let mut guard = self.cache.lock().await;
        if guard.is_none() {
            let map = std::fs::read(&self.cache_path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            *guard = Some(map);
        }
        guard
    }

    pub async fn get(&self, target: &Target, unit: &str) -> Result<WeatherResponse, String> {
        let unit = if unit == "fahrenheit" {
            "fahrenheit"
        } else {
            "celsius"
        };
        let key = format!("{}|{unit}", target.key());
        let now = chrono::Utc::now().timestamp_millis();

        let cached = self
            .load_cache()
            .await
            .as_ref()
            .and_then(|m| m.get(&key).cloned());
        if let Some(c) = &cached {
            if is_fresh(c.fetched_at, now) {
                return Ok(WeatherResponse {
                    here: matches!(target, Target::Here { .. }),
                    report: c.report.clone(),
                    fetched_at: c.fetched_at,
                    stale: false,
                });
            }
        }

        // Reuse the cached place: geocoding the same place again is pointless.
        let place = match (&cached, target) {
            (Some(c), _) => Ok(c.report.place.clone()),
            (None, Target::City(city)) => self.geocode(city).await,
            (None, Target::Here { lat, lon }) => Ok(self.reverse(*lat, *lon).await),
        };
        let fetched = match place {
            Ok(p) => self.forecast(&p, unit).await,
            Err(e) => Err(e),
        };
        match fetched {
            Ok(report) => {
                let entry = CacheEntry {
                    fetched_at: now,
                    report: report.clone(),
                };
                let mut guard = self.load_cache().await;
                let map = guard.get_or_insert_with(HashMap::new);
                map.insert(key, entry);
                if let Ok(bytes) = serde_json::to_vec(map) {
                    if let Err(e) = write_atomic(&self.cache_path, &bytes) {
                        log::warn!("weather cache not saved: {e}");
                    }
                }
                Ok(WeatherResponse {
                    here: matches!(target, Target::Here { .. }),
                    report,
                    fetched_at: now,
                    stale: false,
                })
            }
            Err(e) => match cached {
                Some(c) => Ok(WeatherResponse {
                    here: matches!(target, Target::Here { .. }),
                    report: c.report,
                    fetched_at: c.fetched_at,
                    stale: true,
                }),
                None => Err(e),
            },
        }
    }
}

/// What to report on: a named city, or the position Windows gives us.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    City(String),
    Here { lat: f64, lon: f64 },
}

impl Target {
    /// Coordinates rounded to 0.01° (about 1 km): enough for a forecast, and all that leaves
    /// the machine.
    pub fn here(lat: f64, lon: f64) -> Self {
        let r = |v: f64| (v * 100.0).round() / 100.0;
        Target::Here {
            lat: r(lat),
            lon: r(lon),
        }
    }

    fn key(&self) -> String {
        match self {
            Target::City(c) => c.trim().to_lowercase(),
            Target::Here { lat, lon } => format!("@{lat:.2},{lon:.2}"),
        }
    }
}

#[tauri::command]
pub async fn weather_get(
    service: tauri::State<'_, WeatherService>,
    city: String,
    unit: String,
    here: Option<bool>,
) -> Result<WeatherResponse, String> {
    if city.len() > 100 {
        return Err("not_found".into());
    }
    if here.unwrap_or(false) {
        match locate().await {
            Ok((lat, lon)) => return service.get(&Target::here(lat, lon), &unit).await,
            // Fall back to the city typed in the settings, if any.
            Err(e) if city.trim().is_empty() => return Err(e),
            Err(e) => log::info!("location unavailable ({e}), using the city"),
        }
    }
    if city.trim().is_empty() {
        return Err("not_found".into());
    }
    service.get(&Target::City(city), &unit).await
}

/// Current position from Windows location services (Wi-Fi based, no GPS needed). Errors:
/// `location_denied` when location is turned off for apps, `location_unavailable` otherwise.
async fn locate() -> Result<(f64, f64), String> {
    tauri::async_runtime::spawn_blocking(locate_blocking)
        .await
        .map_err(|_| "location_unavailable".to_string())?
}

#[cfg(windows)]
fn locate_blocking() -> Result<(f64, f64), String> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy};
    use windows::Foundation::TimeSpan;
    let access = Geolocator::RequestAccessAsync()
        .and_then(|op| op.join())
        .map_err(|_| "location_unavailable".to_string())?;
    if access != GeolocationAccessStatus::Allowed {
        return Err("location_denied".into());
    }
    let pos = (|| {
        let g = Geolocator::new()?;
        g.SetDesiredAccuracy(PositionAccuracy::Default)?;
        // A position up to 30 minutes old is fine for weather, and answers instantly.
        let max_age = TimeSpan {
            Duration: 30 * 60 * 10_000_000,
        };
        let timeout = TimeSpan {
            Duration: 15 * 10_000_000,
        };
        let p = g
            .GetGeopositionAsyncWithAgeAndTimeout(max_age, timeout)?
            .join()?
            .Coordinate()?
            .Point()?
            .Position()?;
        windows::core::Result::Ok((p.Latitude, p.Longitude))
    })();
    pos.map_err(|e| {
        log::info!("geolocation failed: {e}");
        "location_unavailable".to_string()
    })
}

#[cfg(not(windows))]
fn locate_blocking() -> Result<(f64, f64), String> {
    Err("location_unavailable".into())
}

pub fn is_fresh(fetched_at: i64, now: i64) -> bool {
    now >= fetched_at && now - fetched_at < FRESH_MS
}

/// "Paris, US" -> ("Paris", Some("US")).
pub fn split_query(q: &str) -> (&str, Option<&str>) {
    match q.split_once(',') {
        Some((name, filter)) => {
            let f = filter.trim();
            (name.trim(), (!f.is_empty()).then_some(f))
        }
        None => (q.trim(), None),
    }
}

#[derive(Debug, Default, Deserialize)]
struct ReverseAddress {
    city: Option<String>,
    town: Option<String>,
    village: Option<String>,
    municipality: Option<String>,
    state: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReverseResponse {
    name: Option<String>,
    #[serde(default)]
    address: ReverseAddress,
}

fn place_from_reverse(found: Option<ReverseResponse>, lat: f64, lon: f64) -> Place {
    let found = found.unwrap_or(ReverseResponse {
        name: None,
        address: ReverseAddress::default(),
    });
    let a = found.address;
    let name = [a.city, a.town, a.village, a.municipality, found.name]
        .into_iter()
        .flatten()
        .find(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "Ma position".into());
    Place {
        name,
        country: a.country,
        country_code: a.country_code.map(|c| c.to_uppercase()),
        admin1: a.state,
        latitude: lat,
        longitude: lon,
    }
}

#[derive(Debug, Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoResult>>,
}

#[derive(Debug, Deserialize)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    country_code: Option<String>,
    admin1: Option<String>,
}

/// First result, or the first one whose country code, country or region matches `filter`.
fn pick_place(results: Vec<GeoResult>, filter: Option<&str>) -> Option<Place> {
    let matches = |r: &GeoResult| {
        let Some(f) = filter else { return true };
        let f = f.to_lowercase();
        [&r.country_code, &r.country, &r.admin1]
            .iter()
            .any(|v| v.as_deref().is_some_and(|v| v.to_lowercase() == f))
    };
    results.into_iter().find(matches).map(|r| Place {
        name: r.name,
        country: r.country,
        country_code: r.country_code,
        admin1: r.admin1,
        latitude: r.latitude,
        longitude: r.longitude,
    })
}

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    current: CurrentRaw,
    hourly: HourlyRaw,
    daily: DailyRaw,
}

#[derive(Debug, Deserialize)]
struct CurrentRaw {
    temperature_2m: f64,
    apparent_temperature: Option<f64>,
    relative_humidity_2m: Option<f64>,
    weather_code: u32,
    wind_speed_10m: Option<f64>,
    is_day: Option<u8>,
}

#[derive(Debug, Deserialize)]
struct HourlyRaw {
    time: Vec<String>,
    temperature_2m: Vec<Option<f64>>,
    weather_code: Vec<Option<u32>>,
}

#[derive(Debug, Deserialize)]
struct DailyRaw {
    time: Vec<String>,
    weather_code: Vec<Option<u32>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_probability_max: Option<Vec<Option<f64>>>,
}

pub fn parse_forecast(text: &str) -> Result<(Current, Vec<Hour>, Vec<Day>), String> {
    let raw: ForecastResponse =
        serde_json::from_str(text).map_err(|_| "bad_response".to_string())?;
    let c = raw.current;
    let current = Current {
        temperature: c.temperature_2m,
        apparent: c.apparent_temperature.unwrap_or(c.temperature_2m),
        humidity: c.relative_humidity_2m.unwrap_or_default(),
        wind: c.wind_speed_10m.unwrap_or_default(),
        code: c.weather_code,
        is_day: c.is_day.unwrap_or(1) == 1,
    };
    let hourly = raw
        .hourly
        .time
        .into_iter()
        .zip(raw.hourly.temperature_2m)
        .zip(raw.hourly.weather_code)
        .filter_map(|((time, t), code)| {
            Some(Hour {
                time,
                temperature: t?,
                code: code?,
            })
        })
        .collect();
    let precip = raw.daily.precipitation_probability_max.unwrap_or_default();
    let daily = raw
        .daily
        .time
        .into_iter()
        .enumerate()
        .filter_map(|(i, date)| {
            Some(Day {
                date,
                code: (*raw.daily.weather_code.get(i)?)?,
                max: (*raw.daily.temperature_2m_max.get(i)?)?,
                min: (*raw.daily.temperature_2m_min.get(i)?)?,
                precipitation: precip.get(i).copied().flatten(),
            })
        })
        .collect();
    Ok((current, hourly, daily))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "latitude": 48.86, "longitude": 2.35, "timezone": "Europe/Paris",
      "current": { "time": "2026-12-12T11:45", "temperature_2m": 6.4, "apparent_temperature": 3.1,
                   "relative_humidity_2m": 81, "weather_code": 3, "wind_speed_10m": 14.2, "is_day": 1 },
      "hourly": { "time": ["2026-12-12T12:00", "2026-12-12T13:00", "2026-12-12T14:00"],
                  "temperature_2m": [6.8, null, 7.5], "weather_code": [3, 61, 61] },
      "daily": { "time": ["2026-12-12", "2026-12-13"], "weather_code": [61, 2],
                 "temperature_2m_max": [8.1, 9.0], "temperature_2m_min": [3.2, null],
                 "precipitation_probability_max": [70, 10] }
    }"#;

    #[test]
    fn parses_open_meteo_forecast() {
        let (current, hourly, daily) = parse_forecast(SAMPLE).unwrap();
        assert_eq!(current.temperature, 6.4);
        assert_eq!(current.apparent, 3.1);
        assert_eq!(current.code, 3);
        assert!(current.is_day);
        // Hours with missing values are skipped instead of failing the whole report.
        assert_eq!(hourly.len(), 2);
        assert_eq!(hourly[1].time, "2026-12-12T14:00");
        assert_eq!(daily.len(), 1);
        assert_eq!(daily[0].precipitation, Some(70.0));
    }

    #[test]
    fn rejects_unexpected_payloads() {
        assert!(parse_forecast("{}").is_err());
        assert!(parse_forecast("<html>").is_err());
    }

    #[test]
    fn splits_city_queries() {
        assert_eq!(split_query("Paris"), ("Paris", None));
        assert_eq!(split_query("  Paris , US "), ("Paris", Some("US")));
        assert_eq!(split_query("Lyon,"), ("Lyon", None));
    }

    fn geo(name: &str, cc: &str, country: &str) -> GeoResult {
        GeoResult {
            name: name.into(),
            latitude: 1.0,
            longitude: 2.0,
            country: Some(country.into()),
            country_code: Some(cc.into()),
            admin1: None,
        }
    }

    #[test]
    fn picks_place_with_country_filter() {
        let results = || {
            vec![
                geo("Paris", "FR", "France"),
                geo("Paris", "US", "États-Unis"),
            ]
        };
        assert_eq!(
            pick_place(results(), None).unwrap().country_code.as_deref(),
            Some("FR")
        );
        assert_eq!(
            pick_place(results(), Some("us"))
                .unwrap()
                .country_code
                .as_deref(),
            Some("US")
        );
        assert_eq!(
            pick_place(results(), Some("états-unis"))
                .unwrap()
                .country_code
                .as_deref(),
            Some("US")
        );
        assert!(pick_place(results(), Some("DE")).is_none());
        assert!(pick_place(vec![], None).is_none());
    }

    fn report(name: &str) -> Report {
        let (current, hourly, daily) = parse_forecast(SAMPLE).unwrap();
        Report {
            place: Place {
                name: name.into(),
                country: None,
                country_code: None,
                admin1: None,
                latitude: 1.0,
                longitude: 2.0,
            },
            unit: "celsius".into(),
            current,
            hourly,
            daily,
        }
    }

    #[test]
    fn rounds_position_and_keys_it() {
        let t = Target::here(45.764_043, 4.835_659);
        assert_eq!(
            t,
            Target::Here {
                lat: 45.76,
                lon: 4.84
            }
        );
        assert_eq!(t.key(), "@45.76,4.84");
        assert_eq!(Target::City(" Lyon ".into()).key(), "lyon");
    }

    #[test]
    fn names_reverse_geocoded_places() {
        let json = r#"{"name":"Villeurbanne","address":{"town":"Villeurbanne","state":"Auvergne-Rhône-Alpes","country":"France","country_code":"fr"}}"#;
        let p = place_from_reverse(serde_json::from_str(json).ok(), 45.77, 4.88);
        assert_eq!(p.name, "Villeurbanne");
        assert_eq!(p.country_code.as_deref(), Some("FR"));
        assert_eq!(p.admin1.as_deref(), Some("Auvergne-Rhône-Alpes"));
        assert_eq!((p.latitude, p.longitude), (45.77, 4.88));
        // No answer (offline): still a usable place.
        assert_eq!(place_from_reverse(None, 1.0, 2.0).name, "Ma position");
    }

    #[tokio::test]
    async fn offline_position_is_named_but_reports_offline() {
        let dir = temp_dir("here");
        let svc = offline_service(&dir);
        assert_eq!(
            svc.get(&Target::here(45.0, 4.0), "celsius")
                .await
                .unwrap_err(),
            "offline"
        );
    }

    /// Endpoints on a closed local port: every request fails like a machine without network.
    fn offline_service(dir: &std::path::Path) -> WeatherService {
        WeatherService::with_endpoints(
            dir.join("weather.json"),
            "http://127.0.0.1:9/geo",
            "http://127.0.0.1:9/reverse",
            "http://127.0.0.1:9/forecast",
        )
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dw-weather-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed_cache(dir: &std::path::Path, fetched_at: i64) {
        let mut map = HashMap::new();
        map.insert(
            "lyon|celsius".to_string(),
            CacheEntry {
                fetched_at,
                report: report("Lyon"),
            },
        );
        std::fs::write(dir.join("weather.json"), serde_json::to_vec(&map).unwrap()).unwrap();
    }

    #[tokio::test]
    async fn offline_without_cache_reports_offline() {
        let dir = temp_dir("nocache");
        let err = offline_service(&dir)
            .get(&Target::City("Lyon".into()), "celsius")
            .await
            .unwrap_err();
        assert_eq!(err, "offline");
    }

    #[tokio::test]
    async fn offline_with_old_cache_serves_stale_report() {
        let dir = temp_dir("stale");
        let old = chrono::Utc::now().timestamp_millis() - 2 * FRESH_MS;
        seed_cache(&dir, old);
        let r = offline_service(&dir)
            .get(&Target::City(" lyon ".into()), "celsius")
            .await
            .unwrap();
        assert!(r.stale);
        assert_eq!(r.fetched_at, old);
        assert_eq!(r.report.place.name, "Lyon");
    }

    #[tokio::test]
    async fn fresh_cache_is_served_without_network() {
        let dir = temp_dir("fresh");
        let recent = chrono::Utc::now().timestamp_millis() - 60_000;
        seed_cache(&dir, recent);
        let r = offline_service(&dir)
            .get(&Target::City("Lyon".into()), "celsius")
            .await
            .unwrap();
        assert!(!r.stale);
        assert_eq!(r.fetched_at, recent);
        // Another unit is a different cache entry: offline and uncached.
        let err = offline_service(&dir)
            .get(&Target::City("Lyon".into()), "fahrenheit")
            .await
            .unwrap_err();
        assert_eq!(err, "offline");
    }

    #[test]
    fn freshness_window() {
        let t = 1_000_000;
        assert!(is_fresh(t, t));
        assert!(is_fresh(t, t + FRESH_MS - 1));
        assert!(!is_fresh(t, t + FRESH_MS));
        // Clock moved backwards: refetch.
        assert!(!is_fresh(t, t - 1));
    }
}
