use symphonia::core::formats::SeekTo;

pub fn seek_to_is_zero(pos: &SeekTo) -> bool {
    match *pos {
        SeekTo::Time { time, .. } => time.is_zero(),
        SeekTo::Timestamp { ts, .. } => ts.is_zero(),
    }
}
