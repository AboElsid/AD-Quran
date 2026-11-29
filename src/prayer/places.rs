use serde::{Deserialize, Serialize};

#[derive(Clone, Copy)]
pub struct CityPreset {
    pub ar: &'static str,
    pub city: &'static str,
    pub country: &'static str,
    pub method: u8,
}

pub const CITY_PRESETS: &[CityPreset] = &[
    CityPreset { ar: "القاهرة، مصر", city: "Cairo", country: "Egypt", method: 5 },
    CityPreset { ar: "الإسكندرية، مصر", city: "Alexandria", country: "Egypt", method: 5 },
    CityPreset { ar: "الجيزة، مصر", city: "Giza", country: "Egypt", method: 5 },
    CityPreset { ar: "المنصورة، مصر", city: "Mansoura", country: "Egypt", method: 5 },
    CityPreset { ar: "مكة المكرمة، السعودية", city: "Makkah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "المدينة المنورة، السعودية", city: "Madinah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "الرياض، السعودية", city: "Riyadh", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "جدة، السعودية", city: "Jeddah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "الدمام، السعودية", city: "Dammam", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "دبي، الإمارات", city: "Dubai", country: "UAE", method: 16 },
    CityPreset { ar: "أبوظبي، الإمارات", city: "Abu Dhabi", country: "UAE", method: 16 },
    CityPreset { ar: "الدوحة، قطر", city: "Doha", country: "Qatar", method: 10 },
    CityPreset { ar: "الكويت، الكويت", city: "Kuwait City", country: "Kuwait", method: 9 },
    CityPreset { ar: "المنامة، البحرين", city: "Manama", country: "Bahrain", method: 8 },
    CityPreset { ar: "مسقط، عُمان", city: "Muscat", country: "Oman", method: 8 },
    CityPreset { ar: "عمّان، الأردن", city: "Amman", country: "Jordan", method: 3 },
    CityPreset { ar: "القدس، فلسطين", city: "Jerusalem", country: "Palestine", method: 3 },
    CityPreset { ar: "بيروت، لبنان", city: "Beirut", country: "Lebanon", method: 3 },
    CityPreset { ar: "دمشق، سوريا", city: "Damascus", country: "Syria", method: 3 },
    CityPreset { ar: "بغداد، العراق", city: "Baghdad", country: "Iraq", method: 3 },
    CityPreset { ar: "الرباط، المغرب", city: "Rabat", country: "Morocco", method: 3 },
    CityPreset { ar: "الدار البيضاء، المغرب", city: "Casablanca", country: "Morocco", method: 3 },
    CityPreset { ar: "الجزائر، الجزائر", city: "Algiers", country: "Algeria", method: 19 },
    CityPreset { ar: "تونس، تونس", city: "Tunis", country: "Tunisia", method: 18 },
    CityPreset { ar: "الخرطوم، السودان", city: "Khartoum", country: "Sudan", method: 5 },
    CityPreset { ar: "إسطنبول، تركيا", city: "Istanbul", country: "Turkey", method: 13 },
    CityPreset { ar: "لندن، بريطانيا", city: "London", country: "UK", method: 3 },
];

#[derive(Clone, Copy)]
pub struct MethodPreset {
    pub id: u8,
    pub name_ar: &'static str,
}

pub const METHOD_PRESETS: &[MethodPreset] = &[
    MethodPreset { id: 5, name_ar: "الهيئة المصرية العامة للمساحة" },
    MethodPreset { id: 4, name_ar: "جامعة أم القرى (مكة المكرمة)" },
    MethodPreset { id: 3, name_ar: "رابطة العالم الإسلامي" },
    MethodPreset { id: 16, name_ar: "دبي" },
    MethodPreset { id: 8, name_ar: "منطقة الخليج" },
    MethodPreset { id: 9, name_ar: "الكويت" },
    MethodPreset { id: 10, name_ar: "قطر" },
    MethodPreset { id: 18, name_ar: "تونس" },
    MethodPreset { id: 19, name_ar: "الجزائر" },
    MethodPreset { id: 13, name_ar: "رئاسة الشؤون الدينية (تركيا)" },
    MethodPreset { id: 2, name_ar: "الجمعية الإسلامية لأمريكا الشمالية" },
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Coordinates {
    pub(super) latitude: f64,
    pub(super) longitude: f64,
}

impl Coordinates {
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return None;
        }
        Some(Self {
            latitude: (latitude * 100.0).round() / 100.0,
            longitude: (longitude * 100.0).round() / 100.0,
        })
    }
}
