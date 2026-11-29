use crate::prayer::Coordinates;

#[cfg(windows)]
mod native {
    use super::Coordinates;
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator, Geoposition};
    use windows::Foundation::{AsyncStatus, IAsyncOperation, TimeSpan};
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};

    struct Apartment;

    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { RoUninitialize() };
        }
    }

    enum Stage {
        Permission(IAsyncOperation<GeolocationAccessStatus>),
        Position {
            _locator: Geolocator,
            request: IAsyncOperation<Geoposition>,
        },
    }

    pub struct LocationRequest {
        stage: Stage,
        _apartment: Apartment,
    }

    const PERMISSION_ERROR: &str =
        "اسمح لتطبيقات سطح المكتب باستخدام الموقع من إعدادات ويندوز، أو اختر المدينة يدوياً.";
    const POSITION_ERROR: &str = "تعذر تحديد موقعك. جرّب مرة أخرى أو اختر المدينة يدوياً.";

    impl LocationRequest {
        pub fn begin() -> Result<Self, &'static str> {
            unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.map_err(|_| PERMISSION_ERROR)?;
            let apartment = Apartment;
            let permission = Geolocator::RequestAccessAsync().map_err(|_| PERMISSION_ERROR)?;
            Ok(Self {
                stage: Stage::Permission(permission),
                _apartment: apartment,
            })
        }

        pub fn poll(&mut self) -> Option<Result<Coordinates, &'static str>> {
            match &self.stage {
                Stage::Permission(request) => match request.Status() {
                    Ok(AsyncStatus::Started) => None,
                    Ok(AsyncStatus::Completed)
                        if request.GetResults() == Ok(GeolocationAccessStatus::Allowed) =>
                    {
                        let Ok(locator) = Geolocator::new() else {
                            return Some(Err(POSITION_ERROR));
                        };
                        let max_age = TimeSpan { Duration: 0 };
                        let timeout = TimeSpan {
                            Duration: 15 * 10_000_000,
                        };
                        let Ok(position) =
                            locator.GetGeopositionAsyncWithAgeAndTimeout(max_age, timeout)
                        else {
                            return Some(Err(POSITION_ERROR));
                        };
                        self.stage = Stage::Position {
                            _locator: locator,
                            request: position,
                        };
                        None
                    }
                    _ => Some(Err(PERMISSION_ERROR)),
                },
                Stage::Position { request, .. } => match request.Status() {
                    Ok(AsyncStatus::Started) => None,
                    Ok(AsyncStatus::Completed) => Some(
                        request
                            .GetResults()
                            .and_then(|fix| fix.Coordinate()?.Point()?.Position())
                            .ok()
                            .and_then(|pos| Coordinates::new(pos.Latitude, pos.Longitude))
                            .ok_or(POSITION_ERROR),
                    ),
                    _ => Some(Err(POSITION_ERROR)),
                },
            }
        }
    }

    impl Drop for LocationRequest {
        fn drop(&mut self) {
            match &self.stage {
                Stage::Permission(request) => {
                    let _ = request.Cancel();
                }
                Stage::Position { request, .. } => {
                    let _ = request.Cancel();
                }
            }
        }
    }
}

#[cfg(windows)]
pub use native::LocationRequest;

#[cfg(not(windows))]
pub struct LocationRequest;

#[cfg(not(windows))]
impl LocationRequest {
    pub fn begin() -> Result<Self, &'static str> {
        Err("تحديد الموقع الحالي متاح على ويندوز. اختر المدينة يدوياً.")
    }

    pub fn poll(&mut self) -> Option<Result<Coordinates, &'static str>> {
        None
    }
}
