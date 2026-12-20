/// Decoded Class A AIS position-report fields from one stored frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AisObservation {
    pub message_id: u8,
    pub repeat: u8,
    pub mmsi: u32,
    pub nav_status: u8,
    pub sog_tenths: u16,
    pub longitude: i32,
    pub latitude: i32,
    pub cog_tenths: u16,
    pub heading: u16,
}
